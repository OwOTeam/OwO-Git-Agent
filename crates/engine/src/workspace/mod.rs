//! What the program can do, independent of who asks: the web interface, the
//! command line or, later, a desktop window.

mod assistant;
mod board;
mod bonds;
mod branch_rules;
mod cards;
mod chatgpt;
mod chats;
mod connect;
mod credit;
mod desks;
mod dropped;
mod fetching;
mod following;
mod forecast;
mod github;
mod hosting;
mod kept_rules;
mod keys;
mod leaks;
mod lists;
mod locks;
mod logo;
mod lookups;
mod packages;
mod papers;
mod people;
mod pictures;
mod plans;
mod proposals;
mod providers;
mod quota;
mod requests;
mod rewrite;
mod rule_changes;
mod screening;
mod servers;
mod sidebar;
mod signing;
mod skill_pack;
mod skills;
mod storage;
mod submodules;
mod syncing;
mod tags;
mod takeover;
mod talk;
mod tasks;
mod terminals;
mod tools;
mod trees;
mod updates;
mod usage;
mod visits;
mod wiki;
mod work;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use owo_git_domain::model::{RepoEntry, Settings};
use serde::Serialize;

pub use board::{BoardView, ClaimWish, NamingCost, OrderView, RemovedTalks, SeenTalk};
pub use bonds::{TimeRow, Timeline};
pub use branch_rules::{BranchRules, OlderView, ProtectedBranches, RulePages, Sight};
pub use chatgpt::ChatGptView;
pub use chats::{Answered, Chat, ChatSummary};
pub use connect::ToolsView;
pub use credit::{DayCredit, DayView};
pub use desks::{Desk, DeskPage, DesksView};
pub use dropped::Place;
pub use following::Heard;
pub use forecast::{Forecast, Plan, RulesAfter, RulesAhead, Target, Told};
pub use github::{AccountSource, GitHubState, ProjectStanding};
pub use hosting::{NewRemote, Published};
pub use kept_rules::KeptRules;
pub use keys::{KeyChange, KeyView, NewKey};
pub use leaks::{Alarm, LeakView, Leaked, LeaksView, PlaceView, Progress};
pub use lists::{TaskPlan, TaskWish, WrittenTasks};
pub use logo::{Picture, ProjectLogo};
pub use papers::LabelChange;
pub use people::CommitCount;
pub use plans::{PlanChange, PlanView};
pub use providers::{ProviderChange, ProviderView};
pub use quota::{QuotaChange, QuotaView};
pub use requests::{Decided, REQUEST, RequestAnswer, RequestView, RequestsView};
pub use rewrite::{Rewriting, Rewritten};
pub use rule_changes::{RulesDone, RulesForm, RulesPlan, RulesPreview, Standing};
pub use screening::{Before, Finding, Mark, Screening};
pub use servers::{Reach, ServerChange, ServerView, ToolServer};
pub use sidebar::RepoSummary;
pub use signing::{SigningChange, SigningState};
pub use skill_pack::{PackCheck, PackDone};
pub use storage::{StorageView, Worktree};
pub use submodules::{
    Advance, NewAddress, NewSubmodule, Newest, Offer, Part, Parting, SubmoduleView, Turn, Updated,
    Walk, Wanted, Way,
};
pub use tags::{ServerTag, ServerTags, Unanswered};
pub use takeover::{Obstacle, Outlook, Preparation};
pub use talk::{Mention, TalkPage};
pub use tasks::{Agreed, IgnoredFiles, NewTask, Task, TaskChanges, TaskSummary, Tree, Verdict};
pub use terminals::TerminalView;
pub use tools::{Caller, TOOLS, Tool, explain};
pub use trees::{BranchView, Elsewhere, Farewell, NewTree, Oblivion, OpenTree, TreeSize, TreeView};
pub use updates::{Outcome, UpdateNews};
pub use usage::{Source, UsageView};
pub use visits::{Stopped, VisitsChange, VisitsView};
pub use wiki::{WikiPlace, WikiView};
pub use work::{ActorView, ChangedPath, Lately, NamedCommit, WorkPage, WorkView};

use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::ledger::Ledger;
use crate::queue::Line;
use crate::store::{Home, Registry, SecretStore, new_entry, read_json, write_json};
use fetching::FetchState;
use providers::ProviderSettings;
use tokio_util::task::TaskTracker;

/// Status checks that run at the same time.
const PARALLEL_CHECKS: usize = 8;

pub struct Workspace {
    home: Home,
    registry: Mutex<Registry>,
    settings: Mutex<Settings>,
    providers: Mutex<ProviderSettings>,
    secrets: SecretStore,
    locks: locks::Locks,
    fetches: Mutex<HashMap<String, FetchState>>,
    github: github::Access,
    counts: people::Counts,
    storage: storage::LastCount,
    /// Lists of packages are read for one project at a time.
    packages: tokio::sync::Mutex<()>,
    skill_places: skills::SkillPlaces,
    /// Settings files of agents are changed one at a time.
    skill_lock: tokio::sync::Mutex<()>,
    boards: board::Boards,
    seen: desks::LastSeen,
    /// Program that opens conversations in the Claude app.
    claude: std::path::PathBuf,
    terminals: terminals::Terminals,
    ledger: Ledger,
    quotas: quota::Quotas,
    updates: updates::Updates,
    plans: plans::Plans,
    tasks: tasks::Tasks,
    /// Questions of the model that wait for the user.
    questions: chats::Questions,
    servers: servers::Servers,
    chatgpt: chatgpt::Access,
    /// Changes of a repository that must not be cut off when the service ends,
    /// even if nobody waits for their result any more.
    pub changes: TaskTracker,
    /// For the list of what is not a secret, and its key.
    marks_lock: tokio::sync::Mutex<()>,
    leaks: leaks::Leaks,
    /// The line of heavy work. Programs without this service wait in it, too.
    pub queue: Line,
    outside: visits::Outside,
    following: following::Following,
    requests: requests::Requests,
    pictures: crate::pictures::OnlinePictures,
}

/// Result for one folder when several are added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddResult {
    pub path: String,
    pub repo: Option<RepoEntry>,
    pub error: Option<&'static str>,
}

impl Workspace {
    pub fn open(home: Home) -> Result<Self> {
        Ok(Workspace {
            registry: Mutex::new(Registry::load(home.data.join("projects.json"))?),
            settings: Mutex::new(
                read_json(&home.config.join("settings.json"))?.unwrap_or_default(),
            ),
            providers: Mutex::new(
                read_json(&home.config.join("providers.json"))?.unwrap_or_default(),
            ),
            secrets: SecretStore::new(&home),
            locks: locks::Locks::default(),
            fetches: Mutex::default(),
            github: github::Access::new(&home),
            counts: people::Counts::default(),
            storage: storage::LastCount::default(),
            packages: tokio::sync::Mutex::default(),
            skill_places: skills::SkillPlaces::new(&home),
            skill_lock: tokio::sync::Mutex::default(),
            boards: board::Boards::new(&home),
            seen: desks::LastSeen::default(),
            claude: talk::locate_claude(),
            terminals: terminals::Terminals::default(),
            ledger: Ledger::open(&home)?,
            quotas: quota::Quotas::open(&home)?,
            updates: updates::Updates::open(&home),
            plans: plans::Plans::open(&home)?,
            tasks: tasks::Tasks::new(&home),
            questions: chats::Questions::default(),
            servers: servers::Servers::open(&home)?,
            chatgpt: chatgpt::Access::new(&home),
            changes: TaskTracker::new(),
            marks_lock: tokio::sync::Mutex::default(),
            leaks: leaks::Leaks::new(&home),
            queue: Line::of(&home),
            outside: visits::Outside::open(&home)?,
            following: following::Following::open(&home)?,
            requests: requests::Requests::default(),
            pictures: crate::pictures::OnlinePictures::new(None),
            home,
        })
    }

    /// Other programs in place of Claude Code and Codex, for tests.
    pub fn with_agents(mut self, claude: &Path, codex: &Path) -> Self {
        self.claude = claude.to_owned();
        self.tasks.set_codex(codex);
        self
    }

    pub fn home(&self) -> &Home {
        &self.home
    }

    // --- Projects -------------------------------------------------------

    pub fn repos(&self) -> Vec<RepoEntry> {
        lock(&self.registry).all().to_vec()
    }

    /// A project, or a further folder of one with the settings of the project.
    pub fn repo(&self, id: &str) -> Result<RepoEntry> {
        let known = lock(&self.registry).get(id);
        known.or_else(|unknown| self.tree_of(id).map(|(tree, _)| tree).ok_or(unknown))
    }

    /// Adds the repository that contains `path`.
    pub async fn add(&self, path: &Path) -> Result<RepoEntry> {
        if !path.is_dir() {
            let path = path.display().to_string();
            return Err(EngineError::new("folder_missing", path));
        }
        let root = Git::new(path).root().await?;
        let root = root.canonicalize().map(without_prefix).unwrap_or(root);
        let mut entry = new_entry(&root);
        // A further folder of a project belongs to it already.
        if let Ok(known) = self.repo(&entry.id) {
            return Ok(known);
        }
        if let Some(around) = self.project_around(&root) {
            entry.group = around.group;
        }
        let added = lock(&self.registry).add(entry)?;
        self.look_back(&added.id, false);
        Ok(added)
    }

    /// One bad folder does not stop the others.
    pub async fn add_many(&self, paths: &[String]) -> Vec<AddResult> {
        let mut results = Vec::new();
        for path in paths {
            let added = self.add(Path::new(path)).await;
            results.push(AddResult {
                path: path.clone(),
                error: added.as_ref().err().map(|error| error.code),
                repo: added.ok(),
            });
        }
        results
    }

    /// Puts a removed project back with its name, group and pin.
    pub fn restore(&self, entry: RepoEntry) -> Result<RepoEntry> {
        // The id decides which folder is used, so it must fit the path.
        if entry.id != new_entry(Path::new(&entry.path)).id {
            return Err(EngineError::code("bad_request"));
        }
        lock(&self.registry).add(entry)
    }

    pub fn update(&self, entry: RepoEntry) -> Result<RepoEntry> {
        if lock(&self.registry).get(&entry.id).is_err() {
            return self.update_parent(entry);
        }
        lock(&self.registry).update(entry)
    }

    /// Takes the project off the list. The folder stays as it is.
    pub fn remove(&self, id: &str) -> Result<RepoEntry> {
        let removed = lock(&self.registry).remove(id)?;
        self.set_followed(&removed.id, false)?;
        Ok(removed)
    }

    pub fn git(&self, id: &str) -> Result<Git> {
        Ok(Git::new(self.repo(id)?.path))
    }

    pub async fn commit(
        &self,
        id: &str,
        message: &str,
        amend: bool,
        accepted: &[String],
    ) -> Result<String> {
        let (git, _guard) = self.git_exclusive(id).await?;
        self.stop_turns(id, accepted).await?;
        let before = if amend { Before::Amend } else { Before::Commit };
        self.stop_secrets(id, &before, accepted).await?;
        let commit = git.commit(message, amend).await?;
        self.look_back(id, false);
        Ok(commit)
    }

    // --- Settings -------------------------------------------------------

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn save_settings(&self, settings: Settings) -> Result<Settings> {
        let mut current = lock(&self.settings);
        write_json(&self.home.config.join("settings.json"), &settings)?;
        if !settings.online_pictures {
            self.pictures.forget();
        }
        *current = settings.clone();
        Ok(settings)
    }
}

/// A thread that panicked while holding the lock leaves valid data behind:
/// every change replaces a whole value.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Windows marks absolute paths with `\\?\`, which other programs do not
/// understand.
fn without_prefix(path: std::path::PathBuf) -> std::path::PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(plain) if !plain.starts_with("UNC") => plain.into(),
        _ => path,
    }
}
