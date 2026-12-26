//! Installs a new version while the service runs: downloads it, waits until
//! nothing is in the middle of something, and hands over to `replace`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use owo_git_domain::model::Updates;
use owo_git_engine::store::Home;
use owo_git_engine::update::{Release, clear};
use owo_git_engine::workspace::{UpdateNews, Workspace};
use owo_git_engine::{EngineError, Result};
use serde::Serialize;
use tokio::sync::Notify;
use tokio::task::{AbortHandle, spawn_blocking};
use tokio_util::task::TaskTracker;

use crate::install;
use crate::replace::Order;

/// Until this program ends, so that open pages can read why.
const NOTICE: Duration = Duration::from_millis(1500);
const LOOK_AGAIN: Duration = Duration::from_millis(500);
/// How long it counts that the window has text in it. The page says so again
/// every 20 seconds, or once a minute if the window is hidden.
const TYPED: Duration = Duration::from_secs(90);
/// Before a download that broke off is tried again by itself.
const PAUSE: Duration = Duration::from_secs(60 * 60);

/// What must not be interrupted, and the way to end the service.
pub struct Running {
    pub work: TaskTracker,
    pub answers: TaskTracker,
    pub stop: Arc<Notify>,
}

pub struct Updater {
    workspace: Arc<Workspace>,
    running: Running,
    state: Mutex<State>,
    started: Instant,
    /// Seconds after `started` at which a page was last in sight.
    seen: AtomicU64,
    /// When the window last said that it has text nobody has saved.
    typed: Mutex<Option<Instant>>,
    pace: Pace,
}

#[derive(Default)]
struct State {
    stage: Option<Stage>,
    /// By itself, so nobody may be using the program.
    quiet: bool,
    task: Option<AbortHandle>,
    /// Why the last try ended before anything was replaced.
    problem: Option<EngineError>,
    /// Version that is not tried again by itself.
    given_up: Option<String>,
    failed_at: Option<Instant>,
    order: Option<Order>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum Stage {
    Downloading {
        received: u64,
        total: u64,
    },
    /// For `git`, `answers`, `tasks`, `terminals` or `page`.
    Waiting {
        reasons: Vec<&'static str>,
    },
    Restarting,
}

/// What the interface shows.
#[derive(Serialize)]
pub struct UpdateView {
    #[serde(flatten)]
    news: UpdateNews,
    /// Whether this program can ever install a version by itself.
    replaces_itself: bool,
    /// Otherwise there is only the page to download from.
    can_install: bool,
    progress: Option<Stage>,
    problem: Option<Problem>,
}

#[derive(Serialize)]
struct Problem {
    code: &'static str,
    detail: String,
}

struct Pace {
    tick: Duration,
    /// Without anybody looking at a page.
    unused: Duration,
}

impl Pace {
    fn new(home: &Home) -> Self {
        // Tests cannot wait for ten minutes.
        let hurry = home.isolated && std::env::var_os("OWO_GIT_AGENT_HURRY").is_some();
        let (tick, unused) = if hurry { (1, 3) } else { (60, 600) };
        Pace {
            tick: Duration::from_secs(tick),
            unused: Duration::from_secs(unused),
        }
    }
}

/// Everything about updates that is not a setting lies here, and only for as
/// long as it is needed.
pub fn folder(home: &Home) -> PathBuf {
    home.data.join("updates")
}

impl Updater {
    pub fn new(workspace: Arc<Workspace>, running: Running) -> Self {
        Updater {
            pace: Pace::new(workspace.home()),
            workspace,
            running,
            state: Mutex::default(),
            started: Instant::now(),
            seen: AtomicU64::new(0),
            typed: Mutex::default(),
        }
    }

    pub fn somebody_is_here(&self) {
        let now = self.started.elapsed().as_secs();
        self.seen.store(now, Ordering::Relaxed);
    }

    pub fn window_has_text(&self, has: bool) {
        let mut typed = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        *typed = has.then(Instant::now);
    }

    /// What would be broken off if the service ended now, and the window with it.
    pub fn unfinished(&self) -> Vec<&'static str> {
        let typed = *self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let text = typed.is_some_and(|at| at.elapsed() < TYPED);
        named([
            ("git", self.has_git_to_finish()),
            ("answers", !self.running.answers.is_empty()),
            ("tasks", self.workspace.has_running_tasks()),
            ("terminals", self.workspace.has_running_terminals()),
            ("text", text),
        ])
    }

    pub fn view(&self) -> UpdateView {
        let news = self.workspace.update_news();
        let state = self.state();
        UpdateView {
            replaces_itself: self.replaces_itself(),
            can_install: news.found.as_ref().is_some_and(|found| self.can(found)),
            news,
            progress: state.stage.clone(),
            problem: state.problem.as_ref().map(|problem| Problem {
                code: problem.code,
                detail: problem.detail.clone(),
            }),
        }
    }

    pub async fn check(&self) -> Result<UpdateView> {
        self.workspace.check_for_update().await?;
        Ok(self.view())
    }

    /// Only an installed program knows which files belong to it. On macOS, an
    /// unsigned program that replaces itself would be stopped by the system.
    fn replaces_itself(&self) -> bool {
        let source = self.workspace.update_source();
        source.is_some_and(|source| source.has_key())
            && cfg!(not(target_os = "macos"))
            && install::is_installed()
    }

    fn can(&self, found: &Release) -> bool {
        found.archive.is_some() && self.replaces_itself()
    }

    /// Starts, and returns at once. If it already waits quietly, it does not
    /// wait for the user any longer.
    pub fn begin(self: &Arc<Self>, quiet: bool) -> Result<()> {
        let found = self.workspace.update_news().found;
        let found = found.ok_or_else(|| EngineError::code("no_update"))?;
        if !self.can(&found) {
            return Err(EngineError::code("update_not_possible"));
        }
        let mut state = self.state();
        if state.stage.is_some() {
            state.quiet &= quiet;
            return Ok(());
        }
        let total = found.archive.as_ref().map_or(0, |archive| archive.size);
        state.stage = Some(Stage::Downloading { received: 0, total });
        state.quiet = quiet;
        state.problem = None;
        tracing::info!(version = found.version, quiet, "update begins");
        let updater = Arc::clone(self);
        let task = tokio::spawn(async move {
            if let Err(error) = updater.install(&found).await {
                tracing::warn!(code = error.code, detail = error.detail, "no update");
                let mut state = updater.state();
                state.stage = None;
                state.failed_at = Some(Instant::now());
                if error.code != "update_unreachable" {
                    state.given_up = Some(found.version);
                }
                state.problem = Some(error);
            }
        });
        state.task = Some(task.abort_handle());
        Ok(())
    }

    /// Possible until the program is being replaced.
    pub fn cancel(&self) {
        let mut state = self.state();
        if matches!(state.stage, Some(Stage::Restarting)) {
            return;
        }
        if let Some(task) = state.task.take() {
            task.abort();
        }
        state.stage = None;
    }

    /// What the program should do after the service has ended.
    pub fn take_order(&self) -> Option<Order> {
        self.state().order.take()
    }

    async fn install(&self, found: &Release) -> Result<()> {
        let missing = || EngineError::code("update_not_possible");
        let (source, archive) = (self.workspace.update_source(), found.archive.as_ref());
        let (source, archive) = (source.ok_or_else(missing)?, archive.ok_or_else(missing)?);
        let folder = folder(self.workspace.home());
        let staged = source
            .fetch(archive, &folder.join("new"), |received| {
                let total = archive.size.max(received);
                self.show(Stage::Downloading { received, total });
            })
            .await?;
        let previous = folder.join("previous");
        let copy = previous.clone();
        spawn_blocking(move || install::keep(&copy))
            .await
            .map_err(|error| EngineError::new("install_failed", error.to_string()))??;
        let quiet = loop {
            match self.may_restart() {
                Some(quiet) => break quiet,
                None => tokio::time::sleep(LOOK_AGAIN).await,
            }
        };
        self.workspace.update_begins(&found.version);
        self.state().order = Some(Order {
            previous,
            staged,
            version: found.version.clone(),
            quiet,
        });
        tokio::time::sleep(NOTICE).await;
        self.running.stop.notify_one();
        Ok(())
    }

    /// Whether it was quiet, once nothing is in the way any more. From then
    /// on, it cannot be cancelled.
    fn may_restart(&self) -> Option<bool> {
        let reasons = self.reasons();
        let mut state = self.state();
        let quiet = state.quiet;
        // Without a stage it was just cancelled.
        let stage = state.stage.as_mut()?;
        if reasons.is_empty() {
            *stage = Stage::Restarting;
            return Some(quiet);
        }
        *stage = Stage::Waiting { reasons };
        None
    }

    fn reasons(&self) -> Vec<&'static str> {
        let quiet = self.state().quiet;
        named([
            ("git", self.has_git_to_finish()),
            ("answers", !self.running.answers.is_empty()),
            ("tasks", self.workspace.has_running_tasks()),
            ("terminals", self.workspace.has_running_terminals()),
            ("page", quiet && !self.is_unused()),
        ])
    }

    /// Also a line that waits for the user in the terminal of an agent: it would
    /// run without an answer.
    fn has_git_to_finish(&self) -> bool {
        !self.running.work.is_empty() || self.workspace.holds_a_line()
    }

    fn is_unused(&self) -> bool {
        let seen = Duration::from_secs(self.seen.load(Ordering::Relaxed));
        self.started.elapsed().saturating_sub(seen) >= self.pace.unused
    }

    /// Runs until the program ends.
    pub async fn look_regularly(self: Arc<Self>) {
        loop {
            tokio::time::sleep(self.pace.tick).await;
            if self.state().stage.is_some() {
                continue;
            }
            // What the last installation left, once it is certain that this
            // version runs.
            let left = folder(self.workspace.home());
            let _ = spawn_blocking(move || clear(&left)).await;
            let mode = self.workspace.settings().updates;
            if mode == Updates::Never {
                continue;
            }
            if self.workspace.update_is_due()
                && let Err(error) = self.workspace.check_for_update().await
            {
                tracing::info!(code = error.code, "no answer about new versions");
            }
            if mode == Updates::Auto && self.may_install_quietly() {
                let _ = self.begin(true);
            }
        }
    }

    fn may_install_quietly(&self) -> bool {
        let UpdateNews { found, result, .. } = self.workspace.update_news();
        let Some(found) = found else {
            return false;
        };
        let failed = result.is_some_and(|last| !last.succeeded && last.version == found.version);
        let hopeless = {
            let state = self.state();
            state.given_up.as_ref() == Some(&found.version)
                || state.failed_at.is_some_and(|at| at.elapsed() < PAUSE)
        };
        !failed && !hopeless && self.can(&found) && self.is_unused() && self.reasons().is_empty()
    }

    /// Nothing after the user cancelled.
    fn show(&self, stage: Stage) {
        if let Some(shown) = &mut self.state().stage {
            *shown = stage;
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The names of what applies.
fn named<const N: usize>(all: [(&'static str, bool); N]) -> Vec<&'static str> {
    let applying = all.into_iter().filter(|(_, applies)| *applies);
    applying.map(|(name, _)| name).collect()
}
