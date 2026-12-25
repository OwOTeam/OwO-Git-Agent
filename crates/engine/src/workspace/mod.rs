//! What the program can do, independent of who asks: the web interface, the
//! command line or, later, a desktop window.

mod assistant;
mod board;
mod board_files;
mod chatgpt;
mod chats;
mod connect;
mod credit;
mod dropped;
mod fetching;
mod forecast;
mod github;
mod hosting;
mod keys;
mod leaks;
mod logo;
mod papers;
mod people;
mod pictures;
mod plans;
mod providers;
mod quota;
mod rewrite;
mod screening;
mod servers;
mod signing;
mod skill_pack;
mod skills;
mod storage;
mod syncing;
mod talk;
mod tasks;
mod terminals;
mod tools;
mod updates;
mod usage;
mod wiki;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use owo_git_domain::model::{RepoEntry, Settings};
use owo_git_domain::status::{ChangeKind, FileChange};
use owo_git_domain::time::rfc3339;
use serde::Serialize;
use tokio::sync::{OwnedMutexGuard, Semaphore};

pub use board::BoardView;
pub use chatgpt::ChatGptView;
pub use chats::{Answered, Chat, ChatSummary};
pub use connect::ToolsView;
pub use credit::{DayCredit, DayView};
pub use dropped::Place;
pub use forecast::{Forecast, Plan, Target};
pub use github::{AccountSource, GitHubState, ProjectStanding};
pub use hosting::{NewRemote, Published};
pub use keys::{KeyChange, KeyView, NewKey};
pub use leaks::{Alarm, LeakView, Leaked, LeaksView, PlaceView, Progress};
pub use logo::{Picture, ProjectLogo};
pub use people::CommitCount;
pub use plans::{PlanChange, PlanView};
pub use providers::{ProviderChange, ProviderView};
pub use quota::{QuotaChange, QuotaView};
pub use rewrite::{Rewriting, Rewritten};
pub use screening::{Before, Finding, Mark, Screening};
pub use servers::{Reach, ServerChange, ServerView, ToolServer};
pub use signing::{SigningChange, SigningState};
pub use skill_pack::{PackCheck, PackDone};
pub use storage::{StorageView, Worktree};
pub use talk::TalkPage;
pub use tasks::{Agreed, NewTask, Task, TaskChanges, TaskSummary, Tree, Verdict};
pub use terminals::TerminalView;
pub use tools::{Caller, TOOLS, Tool, explain};
pub use updates::{Outcome, UpdateNews};
pub use usage::{Source, UsageView};
pub use wiki::{WikiPlace, WikiView};

use crate::error::{EngineError, Result};
use crate::git::{Git, OperationKind};
use crate::ledger::Ledger;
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
    /// One lock per project, so that two commands never change the same
    /// repository at once.
    locks: Locks,
    /// Separate locks for contact with a remote. A server that does not answer
    /// must not keep the user from committing.
    remote_locks: Locks,
    fetches: Mutex<HashMap<String, FetchState>>,
    github: github::Access,
    counts: people::Counts,
    storage: storage::LastCount,
    skill_places: skills::SkillPlaces,
    /// Settings files of agents are changed one at a time.
    skill_lock: tokio::sync::Mutex<()>,
    boards: board::Boards,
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
    pictures: crate::pictures::OnlinePictures,
}

/// Locks by project id.
#[derive(Default)]
struct Locks(Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>);

impl Locks {
    async fn wait(&self, id: &str) -> OwnedMutexGuard<()> {
        let lock = lock(&self.0).entry(id.to_owned()).or_default().clone();
        lock.lock_owned().await
    }
}

/// One row of the sidebar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RepoSummary {
    pub id: String,
    /// Set when the project cannot be read, for example a removed folder.
    pub error: Option<&'static str>,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// Distinct files. A file can be staged and changed again, so the three
    /// numbers below can add up to more.
    pub changed: usize,
    pub staged: usize,
    pub modified: usize,
    pub untracked: usize,
    pub conflicts: usize,
    /// The branch exists only here, although there is a remote.
    pub unpublished: bool,
    pub operation: Option<OperationKind>,
    /// Time of the last successful fetch.
    pub fetched_at: Option<String>,
    pub fetch_error: Option<&'static str>,
    /// Secrets in the history that were pushed.
    pub leaks: Leaked,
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
            locks: Locks::default(),
            remote_locks: Locks::default(),
            fetches: Mutex::default(),
            github: github::Access::new(&home),
            counts: people::Counts::default(),
            storage: storage::LastCount::default(),
            skill_places: skills::SkillPlaces::new(&home),
            skill_lock: tokio::sync::Mutex::default(),
            boards: board::Boards::new(&home),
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

    pub fn repo(&self, id: &str) -> Result<RepoEntry> {
        lock(&self.registry).get(id)
    }

    /// Adds the repository that contains `path`.
    pub async fn add(&self, path: &Path) -> Result<RepoEntry> {
        if !path.is_dir() {
            let path = path.display().to_string();
            return Err(EngineError::new("folder_missing", path));
        }
        let root = Git::new(path).root().await?;
        let root = root.canonicalize().map(without_prefix).unwrap_or(root);
        let added = lock(&self.registry).add(new_entry(&root))?;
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
        lock(&self.registry).update(entry)
    }

    /// Takes the project off the list. The folder stays as it is.
    pub fn remove(&self, id: &str) -> Result<RepoEntry> {
        lock(&self.registry).remove(id)
    }

    pub fn git(&self, id: &str) -> Result<Git> {
        Ok(Git::new(self.repo(id)?.path))
    }

    /// For commands that change something. Keep the guard until they finish.
    pub async fn git_exclusive(&self, id: &str) -> Result<(Git, OwnedMutexGuard<()>)> {
        Ok((self.git(id)?, self.locks.wait(id).await))
    }

    /// For contact with a remote that changes nothing in the folder.
    pub async fn git_with_remote(&self, id: &str) -> Result<(Git, OwnedMutexGuard<()>)> {
        Ok((self.git(id)?, self.remote_locks.wait(id).await))
    }

    pub async fn commit(
        &self,
        id: &str,
        message: &str,
        amend: bool,
        accepted: &[String],
    ) -> Result<String> {
        let (git, _guard) = self.git_exclusive(id).await?;
        let before = if amend { Before::Amend } else { Before::Commit };
        self.stop_secrets(id, &before, accepted).await?;
        let commit = git.commit(message, amend).await?;
        self.look_back(id, false);
        Ok(commit)
    }

    pub async fn summaries(self: &Arc<Self>) -> Vec<RepoSummary> {
        let limit = Arc::new(Semaphore::new(PARALLEL_CHECKS));
        let mut tasks = Vec::new();
        for repo in self.repos() {
            let workspace = Arc::clone(self);
            let limit = Arc::clone(&limit);
            tasks.push(tokio::spawn(async move {
                let _permit = limit.acquire_owned().await;
                workspace.summary(&repo).await
            }));
        }
        let mut summaries = Vec::new();
        for task in tasks {
            summaries.extend(task.await.ok());
        }
        summaries
    }

    async fn summary(&self, repo: &RepoEntry) -> RepoSummary {
        let fetch = self.fetch_state(repo);
        let mut summary = RepoSummary {
            id: repo.id.clone(),
            fetched_at: fetch.succeeded_at.map(|time| rfc3339((time / 1000) as i64)),
            fetch_error: fetch.error,
            leaks: self.leaked(&repo.id).unwrap_or_default(),
            ..RepoSummary::default()
        };
        if !Path::new(&repo.path).is_dir() {
            summary.error = Some("folder_missing");
            return summary;
        }
        let git = Git::new(&repo.path);
        match tokio::try_join!(git.status(), git.operation(), git.remotes()) {
            Ok((status, operation, remotes)) => {
                let new = |change: &&FileChange| change.kind == ChangeKind::Untracked;
                summary.changed = status.changed_files();
                summary.staged = status.staged.len();
                summary.untracked = status.unstaged.iter().filter(new).count();
                summary.modified = status.unstaged.len() - summary.untracked;
                let follows = status.upstream.is_some() && !status.upstream_gone;
                summary.unpublished = !follows
                    && !remotes.is_empty()
                    && status.branch.is_some()
                    && status.head.is_some();
                summary.conflicts = status.conflicts.len();
                summary.branch = status.branch;
                summary.upstream = status.upstream;
                summary.ahead = status.ahead;
                summary.behind = status.behind;
                summary.operation = operation.map(|operation| operation.kind);
            }
            Err(error) => summary.error = Some(error.code),
        }
        summary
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
