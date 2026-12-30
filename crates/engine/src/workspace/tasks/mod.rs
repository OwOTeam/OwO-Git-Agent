//! Hands work to Claude Code or Codex, follows it, and takes the result over
//! or back (ADR-0023).

mod access;
mod check;
mod files;
mod live;
mod record;
mod result;
mod routed;
mod startup;
mod turn;
mod wishes;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::board::Agent;
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::model::{AgentPolicy, AiPolicy, RepoEntry};
use owo_git_domain::task::{Check, Permission, State, branch, title};
use owo_git_domain::usage::Tokens;
use serde::{Deserialize, Serialize};
use tokio_util::task::TaskTracker;

use self::result::take_back;
pub(crate) use live::Live;
pub use live::{Task, Tree};
pub use result::{Agreed, IgnoredFiles, TaskChanges};
pub use routed::{TaskBill, TaskResult};
pub use wishes::Verdict;

use super::board::{fingerprint_now, now, now_exactly};
use super::cards::id_now;
use super::programs::Program;
use super::{TaskPayer, TaskRoute, Workspace, lock};
use crate::agents::{self, Order};
use crate::error::{EngineError, Result};
use crate::git::{Git, Start};
use crate::store::Home;
use owo_git_domain::task::route;

const MOST_LETTERS: usize = 200_000;

pub(super) struct Tasks {
    folder: PathBuf,
    trees: PathBuf,
    live: Mutex<HashMap<String, Arc<Live>>>,
    reserved: Mutex<std::collections::HashSet<String>>,
    /// Tokens of running tasks, for the tools they may use.
    tokens: Mutex<HashMap<String, access::Access>>,
    /// Where the service listens, once it does.
    address: OnceLock<String>,
    codex: PathBuf,
    /// Folder with the program that stands in for `git`.
    guard: OnceLock<PathBuf>,
    /// Agents at work, and checks.
    running: TaskTracker,
    /// The service ends, so nothing new begins.
    stopping: AtomicBool,
}

impl Tasks {
    pub fn new(home: &Home) -> Self {
        Tasks {
            folder: home.data.join("tasks"),
            trees: home.data.join("worktrees"),
            live: Mutex::default(),
            reserved: Default::default(),
            tokens: Mutex::default(),
            address: OnceLock::new(),
            codex: agents::locate("codex", "OWO_GIT_AGENT_CODEX"),
            guard: OnceLock::new(),
            running: TaskTracker::new(),
            stopping: AtomicBool::default(),
        }
    }

    pub fn set_codex(&mut self, program: &Path) {
        self.codex = program.to_owned();
    }

    pub fn bridge(&self, token: &str) -> Option<(Arc<Live>, String)> {
        let keys = lock(&self.tokens);
        let a = keys.values().find(|a| {
            a.bridge
                .as_ref()
                .is_some_and(|key| crate::keyed::same(key, token))
        })?;
        Some((a.live.clone(), a.connection.clone()))
    }
    pub fn caller(&self, token: &str) -> Option<(Arc<Live>, String)> {
        lock(&self.tokens)
            .get(token)
            .map(|a| (Arc::clone(&a.live), a.connection.clone()))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTask {
    #[serde(default)]
    pub route: Option<TaskRoute>,
    #[serde(default)]
    pub seen_route: Option<String>,
    pub agent: Agent,
    pub permission: Permission,
    /// Works in a new folder on a new branch.
    pub tree: bool,
    pub push: bool,
    /// Chosen for this task. Without it, the project and the settings decide.
    #[serde(default)]
    pub model: Option<AgentModel>,
    /// What they decide, as the user has seen it. If something else counts by
    /// now, the task does not begin.
    #[serde(default)]
    pub seen_model: Option<AgentModel>,
    pub text: String,
    pub check: Option<Check>,
    /// The card of the board that it is about.
    #[serde(default)]
    pub card: Option<String>,
    /// The number of the board with this id. It does not come with the body.
    #[serde(skip)]
    pub seen_board: Option<u64>,
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bill: Option<TaskBill>,
    pub starting: bool,
    pub route: Option<TaskRoute>,
    pub provider_name: Option<String>,
    pub payer: Option<TaskPayer>,
    pub result: Option<TaskResult>,
    pub id: String,
    pub title: String,
    pub agent: Agent,
    pub state: State,
    pub branch: Option<String>,
    pub updated_at: String,
}

impl Workspace {
    /// Tells where the tools for agents are. Called once by the service.
    pub fn listens_at(&self, address: String) {
        let _ = self.tasks.address.set(address);
    }

    /// Agents find this program first when they look for `git`.
    pub fn guards_git_with(&self, folder: PathBuf) {
        let _ = self.tasks.guard.set(folder);
    }

    pub(super) fn path_of(&self, program: Program) -> &Path {
        match program {
            Program::Claude => &self.claude,
            Program::Codex => &self.tasks.codex,
            Program::Antigravity => &self.antigravity,
        }
    }

    pub(super) fn program_of(&self, agent: Agent) -> &Path {
        self.path_of(Program::from(agent))
    }

    /// Conversations that belong to a task. It can go on with them.
    pub(super) fn task_conversations(&self, id: &str) -> Result<Vec<String>> {
        let tasks = self.tasks(id)?.into_iter();
        let live = tasks.filter_map(|task| self.live_task(id, &task.id).ok());
        Ok(live.filter_map(|live| live.task().conversation).collect())
    }

    pub fn task(&self, id: &str, task: &str) -> Result<Task> {
        Ok(self.live_task(id, task)?.task())
    }

    pub async fn begin_task(self: &Arc<Self>, id: &str, mut new: NewTask) -> Result<Task> {
        let text = checked(&new.text)?;
        let repo = self.project(id)?;
        let id = repo.id.as_str();
        if let Some(route) = &new.route {
            new.agent = route::executor(&route.provider);
        } else {
            if new.seen_route.is_some() {
                return Err(EngineError::code("relay_route_required"));
            }
            self.may_see(&repo, new.agent)?;
        }
        if new.permission == Permission::Plan && (new.push || new.tree) {
            return Err(EngineError::new("bad_request", "plan"));
        }
        if new.check.as_ref().is_some_and(|check| !check.is_valid()) {
            return Err(EngineError::new("bad_request", "check"));
        }
        let _slot = self.reserve_folder(id, new.tree, new.permission)?;
        if new.route.is_none() {
            self.before_task(new.agent).await?;
        }
        if !new.tree {
            self.is_free(&repo.id, new.permission)?;
        }
        if let Some(card) = &new.card {
            // It must be clear which card the user means, before anything begins.
            let board = self.load_board(id)?;
            id_now(&board, &CardRef::new(card, new.seen_board))?;
        }
        let (model, binding) = if let Some(route) = &new.route {
            let model = route::validate(route).map_err(EngineError::code)?;
            let bound = self
                .bind_task(&repo, route, new.permission, new.seen_route.as_deref())
                .await?;
            (model, Some(bound))
        } else {
            (
                self.model_for_task(&repo, new.agent, new.model, new.seen_model)?,
                None,
            )
        };
        let task_id = fingerprint_now(text);
        let title = title(text);
        let (git, guard) = self.git_exclusive(id).await?;
        if !new.tree {
            self.is_free(id, new.permission)?;
        }
        let tree = if new.tree {
            let short: String = task_id.chars().take(8).collect();
            let tree = Tree {
                folder: self.tasks.trees.join(&repo.id).join(short),
                branch: branch(&title, &task_id),
            };
            let start = Start::New {
                name: tree.branch.clone(),
                start: None,
            };
            git.add_worktree(&tree.folder, &start).await?;
            self.link_skill_pack(&repo, &tree.folder).await;
            Some(tree)
        } else {
            None
        };
        let place = tree
            .as_ref()
            .map_or_else(|| git.clone(), |tree| Git::new(&tree.folder));
        let beginning = match place.begin(&task_id).await {
            Ok(beginning) => beginning,
            Err(error) => {
                take_back(&git, tree.as_ref(), &task_id).await;
                return Err(error);
            }
        };
        let task = Task {
            starting: false,
            payer: binding.as_ref().map(|b| b.payer),
            provider_name: new.route.as_ref().map(|r| self.name_of(&r.provider)),
            route: new.route.clone(),
            bill: binding.as_ref().map(|_| TaskBill::default()),
            binding,
            result: None,
            id: task_id.clone(),
            title,
            agent: new.agent,
            permission: new.permission,
            push: new.push,
            model: model.model,
            effort: model.effort,
            works: None,
            state: State::Working,
            created_at: now(),
            updated_at: now_exactly(),
            tree: tree.clone(),
            beginning,
            conversation: None,
            steps: Vec::new(),
            command_displays: Default::default(),
            command_outputs: Default::default(),
            tokens: Tokens::default(),
            counted: None,
            check: new.check,
            tries: 0,
        };
        let live = match Live::new(task, &self.task_folder(id, new.route.is_some())) {
            Ok(live) => Arc::new(live),
            Err(error) => {
                take_back(&git, tree.as_ref(), &task_id).await;
                return Err(error);
            }
        };
        // From here on, the notes say that the folder belongs to the task.
        lock(&self.tasks.live).insert(task_id, Arc::clone(&live));
        // Never install a persistent lock before there is a record to recover.
        let locked = match &tree {
            Some(tree) if new.route.is_some() => {
                git.lock_worktree(&tree.folder, &result::lock_reason(&live.task().id))
                    .await
            }
            _ => Ok(()),
        };
        drop(guard);
        let started = match locked {
            Ok(()) => self.run_task(&repo, &live, text).await,
            Err(error) => Err(error),
        };
        if let Err(error) = started {
            // Nothing has happened yet, so nothing should be left of it.
            if let Err(error) = self.forget_task(id, &live).await {
                live.change(|task| task.problem(error.code, String::new()))?;
                return Err(error);
            }
            return Err(error);
        }
        self.remember_route(id, new.route.as_ref());
        if let Some(card) = &new.card {
            let card = CardRef::new(card, new.seen_board);
            self.claim_for_task(id, card, &live.task());
        }
        Ok(live.task())
    }

    pub async fn answer_task(
        &self,
        id: &str,
        task: &str,
        request: &str,
        allow: bool,
    ) -> Result<()> {
        self.live_task(id, task)?.answer(request, allow).await
    }

    pub async fn stop_task(&self, id: &str, task: &str) -> Result<()> {
        let live = self.live_task(id, task)?;
        if live.cancel_start() {
            return Ok(());
        }
        let now = live.task();
        if !now.state.is_active() {
            return Ok(());
        }
        if now.route.is_some() {
            // Between two rounds there may be neither a check nor a ticket.
            live.stop_requested.store(true, Ordering::Release);
            live.stop_check();
            self.stop_relay(id, task);
            return Ok(());
        }
        if live.stop_check() {
            return Ok(());
        }
        live.order(Order::Stop).await
    }

    /// Before the service stops. The agents end with their wires, and checks
    /// together with everything they have started.
    pub fn stop_all_tasks(&self) {
        self.tasks.stopping.store(true, Ordering::Relaxed);
        self.stop_all_relays();
        for (_, access) in lock(&self.tasks.tokens).drain() {
            access.live.disconnect();
        }
        for live in lock(&self.tasks.live).values() {
            live.cancel_start();
            live.stop_check();
        }
    }

    pub fn has_running_tasks(&self) -> bool {
        !self.tasks.running.is_empty()
    }

    /// Until all agents and checks have ended.
    pub async fn tasks_have_ended(&self) {
        self.tasks.running.close();
        self.tasks.running.wait().await;
    }

    /// The agent opens files by itself and sends them to its provider. A yes
    /// for the other AI features, which leave out secrets, is not one for this.
    pub(super) fn may_see(&self, repo: &RepoEntry, agent: Agent) -> Result<()> {
        let name = Program::from(agent).name();
        match (repo.ai_policy, repo.agent_policy) {
            (AiPolicy::LocalOnly, _) => Err(EngineError::code("ai_local_only")),
            (_, AgentPolicy::Ask) => Err(EngineError::new("agent_consent_needed", name)),
            (_, AgentPolicy::Allow) => Ok(()),
        }
    }
}

fn checked(text: &str) -> Result<&str> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MOST_LETTERS {
        return Err(EngineError::new("bad_request", "text"));
    }
    Ok(text)
}
