//! What the program can do, independent of who asks: the web interface, the
//! command line or, later, a desktop window.

mod adding;
mod agent_models;
mod asks;
mod assistant;
mod at_work;
mod batches;
mod board;
mod bonds;
mod branch_rules;
mod cards;
mod chatgpt;
mod chats;
mod connect;
mod consents;
mod context_limits;
mod credit;
mod desks;
mod dropped;
mod feedback;
mod fetching;
mod following;
mod forecast;
mod forgetting;
mod from_records;
mod github;
mod holding;
mod hooks;
mod hosting;
mod keepsake;
mod kept_rules;
mod keys;
mod lamps;
mod leaks;
mod lists;
mod locks;
mod logo;
mod lookups;
mod paces;
mod packages;
mod papers;
mod people;
mod pictures;
mod places;
mod plans;
mod proposals;
mod providers;
mod quota;
mod quotas;
mod relay;
mod requests;
mod reserve;
mod rewrite;
mod rule_changes;
mod screening;
mod servers;
mod settings;
mod shared_talks;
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
mod talk_usage;
mod tasks;
mod terminals;
mod tools;
mod transfers;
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
use owo_git_domain::programs;

pub use adding::{AddResult, Candidate};
pub use agent_models::AgentOffersView;
pub use asks::AsksView;
pub use batches::{BatchChange, BatchStart, BatchView, SeenItem};
pub use board::{BoardView, ClaimWish, NamingCost, OrderView, RemovedTalks, SeenTalk};
pub use bonds::{TimeRow, Timeline};
pub use branch_rules::{BranchRules, OlderView, ProtectedBranches, RulePages, Sight};
pub use chatgpt::ChatGptView;
pub use chats::{Answered, Chat, ChatSummary, ChatView};
pub use connect::ToolsView;
pub use context_limits::{ContextLimit, ContextLimitSource};
pub use credit::{DayCredit, DayView};
pub use desks::{Desk, DeskPage, DesksView, Followed};
pub use dropped::Place;
pub use feedback::{FEEDBACK_PLATFORM, preview_feedback};
pub use following::Heard;
pub use forecast::{Forecast, Plan, RulesAfter, RulesAhead, Target, Told};
pub use github::{AccountSource, GitHubState, ProjectStanding};
pub use holding::MissedView;
pub use hooks::{AgentHook, FollowedProject, HoldHook, HooksView, remove_hooks};
pub use hosting::{NewRemote, Published};
pub use keepsake::{KeepsakeView, Thanks};
pub use kept_rules::KeptRules;
pub use keys::{KeyChange, KeyView, NewKey};
pub use lamps::ProjectLamp;
pub use leaks::{Alarm, LeakView, Leaked, LeaksView, PlaceView, Progress};
pub use lists::{TaskPlan, TaskWish, WrittenTasks};
pub use logo::{Picture, ProjectLogo};
pub use papers::{LabelChange, WrittenLine};
pub use people::CommitCount;
pub use plans::{PlanChange, PlanView};
pub use programs::Program;
pub use providers::{ProviderChange, ProviderView};
pub use quota::{QuotaChange, QuotaView};
pub use relay::{
    CodexHome, Context, Payer as TaskPayer, TaskModels, TaskPreview, TaskRoute, Ticket,
    ToolAbility, ToolTrial,
};
pub use requests::{
    Decided, REQUEST, ReadAnswer, ReadDecision, ReadView, RequestAnswer, RequestView, RequestsView,
    SharingLevel, SharingView,
};
pub use rewrite::{Rewriting, Rewritten};
pub use rule_changes::{RulesDone, RulesForm, RulesPlan, RulesPreview, Standing};
pub use screening::{Before, Finding, Mark, Screening};
pub use servers::{
    Addition, Agreement, FieldView, MarketDetail, MarketPage, MarketShown, MarketUpdate, NewServer,
    News, OriginView, Reach, ServerChange, ServerView, ToolServer, UpdateShown, WayKind,
};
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
pub use talk_usage::{ModelTokens, MonthTokens, ProjectTokens, SpenderTokens, TalkTokens};
pub use talk_usage::{Progress as TalkProgress, Span, TalkUsageView};
pub(crate) use tasks::Live;
pub use tasks::{Agreed, IgnoredFiles, NewTask, Task, TaskChanges, TaskSummary, Tree, Verdict};
pub use terminals::{ShellChoice, ShellChoices, ShellId, TerminalView};
pub use tools::{Caller, TOOLS, Tool, explain, reads_project};
pub use transfers::{EndView, TransferView};
pub use trees::{BranchView, Elsewhere, Farewell, NewTree, Oblivion, OpenTree, TreeSize, TreeView};
pub use updates::{Outcome, UpdateNews};
pub use usage::{Source, UsageView};
pub use visits::{Stopped, VisitsChange, VisitsView, Whereabouts};
pub use wiki::{WikiPlace, WikiView};
pub use work::{ActorView, ChangedPath, Lately, NamedCommit, WorkPage, WorkView};

pub use crate::transfer::{Item as TransferItem, Large, Load, Outcome as TransferOutcome, Peer};

use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::ledger::Ledger;
use crate::one_thread::OneThread;
use crate::queue::Line;
use crate::store::{Home, Keyring, Registry, SecretStore, new_entry, read_json, read_settings};
use fetching::FetchState;
use providers::ProviderSettings;
use tokio_util::task::TaskTracker;

/// Status checks that run at the same time.
const PARALLEL_CHECKS: usize = 8;

pub struct Workspace {
    home: Home,
    registry: Mutex<relay::Projects>,
    tries: relay::Cache,
    context_limits: context_limits::Limits,
    settings: Mutex<Settings>,
    // A connection must read its URL and key from the same save.
    provider_access: tokio::sync::RwLock<()>,
    providers: Mutex<ProviderSettings>,
    secrets: SecretStore,
    locks: locks::Locks,
    fetches: Mutex<HashMap<String, FetchState>>,
    transfers: transfers::Transfers,
    github: github::Access,
    counts: people::Counts,
    storage: storage::LastCount,
    /// The packages of one project are read once at a time.
    packages: packages::Lane,
    skill_places: skills::SkillPlaces,
    /// Settings files of agents are changed one at a time.
    skill_lock: tokio::sync::Mutex<()>,
    boards: board::Boards,
    seen: desks::LastSeen,
    /// Where the records of agents are put together, see `from_records.rs`.
    records: OneThread,
    /// Program that opens conversations in the Claude app.
    claude: std::path::PathBuf,
    /// Program that reports Antigravity subscription limits (`agy`).
    antigravity: std::path::PathBuf,
    terminals: terminals::Terminals,
    ledger: Ledger,
    talk_usage: talk_usage::TalkUsage,
    quotas: quota::Quotas,
    updates: updates::Updates,
    plans: plans::Plans,
    reserves: reserve::Reserves,
    offers: agent_models::AgentOffers,
    tasks: tasks::Tasks,
    batches: batches::Batches,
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
    holding: holding::Holding,
    requests: requests::Requests,
    asking: Mutex<Vec<asks::Active>>,
    _service: Option<locks::ServiceLock>,
    pictures: crate::pictures::OnlinePictures,
    keepsake: keepsake::Keepsake,
}

impl Workspace {
    /// Only the service can recover interrupted questions. Hooks use open.
    pub fn open_service(home: Home) -> Result<Self> {
        let guard = Self::lock_service(&home)?;
        let mut ws = Self::open(home)?;
        asks::recover(&ws.home, &lock(&ws.registry))?;
        ws._service = Some(guard);
        Ok(ws)
    }

    pub fn open(home: Home) -> Result<Self> {
        let registry = Registry::load(home.data.join("projects.json"))?;
        let requests = requests::Requests::new(&home, &registry)?;
        Ok(Workspace {
            registry: Mutex::new(relay::Projects::new(registry)),
            tries: Default::default(),
            context_limits: Default::default(),
            settings: Mutex::new(read_settings(&home.config.join("settings.json"))?),
            provider_access: Default::default(),
            providers: Mutex::new(
                read_json(&home.config.join("providers.json"))?.unwrap_or_default(),
            ),
            secrets: SecretStore::new(&home),
            locks: locks::Locks::default(),
            fetches: Mutex::default(),
            transfers: transfers::Transfers::default(),
            github: github::Access::new(&home),
            counts: people::Counts::default(),
            storage: storage::LastCount::default(),
            packages: packages::Lane::default(),
            skill_places: skills::SkillPlaces::new(&home),
            skill_lock: tokio::sync::Mutex::default(),
            boards: board::Boards::new(&home),
            seen: desks::LastSeen::default(),
            records: OneThread::default(),
            claude: talk::locate_claude(),
            antigravity: crate::agents::locate("agy", "OWO_GIT_AGENT_ANTIGRAVITY"),
            terminals: terminals::Terminals::default(),
            ledger: Ledger::open(&home)?,
            talk_usage: talk_usage::TalkUsage::new(&home),
            quotas: quota::Quotas::open(&home)?,
            updates: updates::Updates::open(&home),
            plans: plans::Plans::open(&home)?,
            reserves: reserve::Reserves::open(&home)?,
            offers: agent_models::AgentOffers::default(),
            tasks: tasks::Tasks::new(&home),
            batches: batches::Batches::new(&home),
            questions: chats::Questions::default(),
            servers: servers::Servers::open(&home)?,
            chatgpt: chatgpt::Access::new(&home),
            changes: TaskTracker::new(),
            marks_lock: tokio::sync::Mutex::default(),
            leaks: leaks::Leaks::new(&home),
            queue: Line::of(&home),
            outside: visits::Outside::open(&home)?,
            following: following::Following::open(&home)?,
            holding: holding::Holding::open(&home)?,
            requests,
            asking: Mutex::default(),
            _service: None,
            pictures: crate::pictures::OnlinePictures::new(None),
            keepsake: keepsake::Keepsake::new(&home),
            home,
        })
    }

    /// Other programs in place of Claude Code and Codex, for tests.
    /// Also disables the real `agy` so tests never touch it by accident.
    pub fn with_agents(mut self, claude: &Path, codex: &Path) -> Self {
        self.claude = claude.to_owned();
        self.tasks.set_codex(codex);
        self.antigravity = std::path::PathBuf::from("/no/antigravity");
        self
    }

    /// Another program in place of Antigravity (`agy`), for tests.
    pub fn with_antigravity(mut self, antigravity: &Path) -> Self {
        self.antigravity = antigravity.to_owned();
        self
    }

    /// Another keyring in place of the one of the system, for tests.
    pub fn with_keyring(mut self, keyring: std::sync::Arc<dyn Keyring>) -> Self {
        self.secrets = self.secrets.with_keyring(keyring);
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

    /// Puts a removed project back with its name, group and pin.
    pub fn restore(&self, entry: RepoEntry) -> Result<RepoEntry> {
        // The id decides which folder is used, so it must fit the path.
        if entry.id != new_entry(Path::new(&entry.path)).id {
            return Err(EngineError::code("bad_request"));
        }
        lock(&self.registry).add(entry)
    }

    pub fn update(&self, entry: RepoEntry) -> Result<RepoEntry> {
        agent_models::check_models(&entry.agent_models)?;
        if lock(&self.registry).get(&entry.id).is_err() {
            return self.update_parent(entry);
        }
        self.update_listed(entry)
    }

    /// Takes the project off the list. The folder stays as it is.
    pub fn remove(&self, id: &str) -> Result<RepoEntry> {
        let removed = self.remove_listed(id)?;
        self.set_followed(&removed.id, false)?;
        self.set_held(&removed.id, false)?;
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
        if git.operation().await?.is_some() {
            git.prepare_step(crate::git::OperationStep::Continue, None, None)
                .await?;
        }
        let before = if amend { Before::Amend } else { Before::Commit };
        self.stop_secrets(id, &before, accepted).await?;
        let commit = git.commit(message, amend).await?;
        self.look_back(id, false);
        Ok(commit)
    }
}

/// A thread that panicked while holding the lock leaves valid data behind:
/// every change replaces a whole value.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
