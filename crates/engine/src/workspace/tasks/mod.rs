//! Hands work to Claude Code or Codex, follows it, and takes the result over
//! or back (ADR-0023).

mod check;
mod live;
mod result;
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
pub(super) use live::Live;
pub use live::{Task, Tree};
pub use result::{Agreed, IgnoredFiles, TaskChanges};
pub use wishes::Verdict;

use super::board::{fingerprint_now, now, now_exactly};
use super::cards::id_now;
use super::programs::Program;
use super::{Workspace, lock};
use crate::agents::{self, Order};
use crate::error::{EngineError, Result};
use crate::git::{Git, Start};
use crate::store::Home;

const MOST_LETTERS: usize = 200_000;

pub(super) struct Tasks {
    folder: PathBuf,
    trees: PathBuf,
    live: Mutex<HashMap<String, Arc<Live>>>,
    /// Tokens of running tasks, for the tools they may use.
    tokens: Mutex<HashMap<String, (Arc<Live>, String)>>,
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

    pub fn of_token(&self, token: &str) -> Option<Arc<Live>> {
        self.caller(token).map(|(live, _)| live)
    }

    pub fn caller(&self, token: &str) -> Option<(Arc<Live>, String)> {
        lock(&self.tokens).get(token).cloned()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTask {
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

    /// Latest first.
    pub fn tasks(&self, id: &str) -> Result<Vec<TaskSummary>> {
        let mut tasks = Vec::new();
        for entry in std::fs::read_dir(self.task_folder(id)?)
            .into_iter()
            .flatten()
        {
            let path = entry?.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            // One damaged file does not hide the others.
            match self.live_task(id, &name) {
                Ok(live) => {
                    let task = live.task();
                    tasks.push(TaskSummary {
                        branch: task.tree.map(|tree| tree.branch),
                        id: task.id,
                        title: task.title,
                        agent: task.agent,
                        state: task.state,
                        updated_at: task.updated_at,
                    });
                }
                Err(error) => tracing::warn!(%error, "task skipped"),
            }
        }
        tasks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(tasks)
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

    pub async fn begin_task(self: &Arc<Self>, id: &str, new: NewTask) -> Result<Task> {
        let text = checked(&new.text)?;
        let repo = self.project(id)?;
        let id = repo.id.as_str();
        self.may_see(&repo, new.agent)?;
        if new.permission == Permission::Plan && (new.push || new.tree) {
            return Err(EngineError::new("bad_request", "plan"));
        }
        if new.check.as_ref().is_some_and(|check| !check.is_valid()) {
            return Err(EngineError::new("bad_request", "check"));
        }
        self.before_task(new.agent).await?;
        if !new.tree {
            self.is_free(&repo.id, new.permission)?;
        }
        if let Some(card) = &new.card {
            // It must be clear which card the user means, before anything begins.
            let board = self.load_board(id)?;
            id_now(&board, &CardRef::new(card, new.seen_board))?;
        }
        let model = self.model_for_task(&repo, new.agent, new.model, new.seen_model)?;
        let task_id = fingerprint_now(text);
        let title = title(text);
        let (git, guard) = self.git_exclusive(id).await?;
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
            tree,
            beginning,
            conversation: None,
            steps: Vec::new(),
            tokens: Tokens::default(),
            counted: None,
            check: new.check,
            tries: 0,
        };
        let live = Arc::new(Live::new(task, &self.task_folder(id)?)?);
        // From here on, the notes say that the folder belongs to the task.
        drop(guard);
        lock(&self.tasks.live).insert(task_id, Arc::clone(&live));
        if let Err(error) = self.run_task(&repo, &live, text).await {
            // Nothing has happened yet, so nothing should be left of it.
            if let Err(error) = self.forget_task(id, &live).await {
                tracing::warn!(%error, "task that never began is still there");
            }
            return Err(error);
        }
        if let Some(card) = &new.card {
            let card = CardRef::new(card, new.seen_board);
            self.claim_for_task(id, card, &live.task());
        }
        Ok(live.task())
    }

    /// Goes on with a task that has ended its turn.
    pub async fn say_to_task(self: &Arc<Self>, id: &str, task: &str, text: &str) -> Result<Task> {
        let text = checked(text)?;
        let repo = self.project(id)?;
        let live = self.live_task(id, task)?;
        let now = live.task();
        if now.state.is_closed() {
            return Err(EngineError::code("task_closed"));
        }
        if now.state.is_active() {
            return Err(EngineError::code("task_running"));
        }
        self.may_see(&repo, now.agent)?;
        if now.tree.is_none() {
            self.is_free(&repo.id, now.permission)?;
        }
        self.before_task(now.agent).await?;
        live.change(|task| task.tries = 0)?;
        self.run_task(&repo, &live, text).await?;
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
        if !live.task().state.is_active() || live.stop_check() {
            return Ok(());
        }
        live.order(Order::Stop).await
    }

    /// Before the service stops. The agents end with their wires, and checks
    /// together with everything they have started.
    pub fn stop_all_tasks(&self) {
        self.tasks.stopping.store(true, Ordering::Relaxed);
        for (_, (live, _)) in lock(&self.tasks.tokens).drain() {
            live.disconnect();
        }
        for live in lock(&self.tasks.live).values() {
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

    /// Two agents that change the same files would undo each other's work.
    fn is_free(&self, project: &str, permission: Permission) -> Result<()> {
        if permission == Permission::Plan {
            return Ok(());
        }
        let folder = self.task_folder(project)?;
        // Also those whose check is running.
        let busy = lock(&self.tasks.live).values().any(|live| {
            let task = lock(&live.task);
            task.tree.is_none()
                && task.permission != Permission::Plan
                && task.state.is_active()
                && live.is_in(&folder)
        });
        if busy {
            return Err(EngineError::code("task_running"));
        }
        Ok(())
    }

    fn task_folder(&self, id: &str) -> Result<PathBuf> {
        // The id comes from an address. Only known projects have a folder.
        Ok(self.tasks.folder.join(self.project(id)?.id))
    }

    pub(super) fn live_task(&self, id: &str, task: &str) -> Result<Arc<Live>> {
        let folder = self.task_folder(id)?;
        let unknown = || EngineError::new("unknown_task", task);
        if task.is_empty() || !task.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(unknown());
        }
        let mut all = lock(&self.tasks.live);
        if let Some(live) = all.get(task) {
            return if live.is_in(&folder) {
                Ok(Arc::clone(live))
            } else {
                Err(unknown())
            };
        }
        let live = Live::read(folder.join(format!("{task}.json")))?.ok_or_else(unknown)?;
        let live = Arc::new(live);
        all.insert(task.to_owned(), Arc::clone(&live));
        Ok(live)
    }
}

fn checked(text: &str) -> Result<&str> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MOST_LETTERS {
        return Err(EngineError::new("bad_request", "text"));
    }
    Ok(text)
}
