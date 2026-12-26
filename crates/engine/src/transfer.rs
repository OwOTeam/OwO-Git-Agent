//! One operation of the user with a remote: how far it is, and the wish to
//! stop it. Git reports to it, and the interface asks for it.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use owo_git_domain::transfer::{Kind, Progress, Step, Work};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::error::{EngineError, Result};

/// The remote that is being asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Peer {
    pub name: String,
    pub github: bool,
    /// If there are several, they are asked one after the other.
    pub number: usize,
    pub count: usize,
}

/// Which submodule in the agreed update is being processed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Item {
    pub number: usize,
    pub count: usize,
}

/// What a push has to send at most. What the server has already can be more
/// than what is known here, and then less is sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Load {
    pub bytes: u64,
    pub commits: u64,
    pub files: u64,
    pub largest: Option<Large>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Large {
    pub path: String,
    /// As it is stored, because that is what is sent.
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    /// It was cut off, but the server had everything already.
    Arrived,
    Stopped,
    Failed,
    /// It was cut off, and nobody knows whether it has arrived.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    pub at: Instant,
    pub outcome: Outcome,
    pub error: Option<EngineError>,
    /// What had come from the remote, or gone to it, at which it ended early.
    pub bytes: Option<u64>,
    /// Fetch remotes, tag batches, or submodules that finished successfully.
    pub updated: usize,
}

/// How much of a push was handed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handed {
    Nothing,
    Part,
    All,
}

#[derive(Debug)]
pub struct Transfer {
    kind: Kind,
    state: Mutex<State>,
    stop: CancellationToken,
}

/// What there is to say about it at one moment.
#[derive(Debug, Clone)]
pub struct State {
    pub step: Step,
    /// Numbers of this step.
    pub progress: Option<Progress>,
    pub peer: Option<Peer>,
    pub item: Option<Item>,
    pub load: Option<Load>,
    pub began: Instant,
    /// The last sign of life.
    pub heard: Instant,
    pub end: Option<End>,
    /// What came from the remotes before this one.
    moved: u64,
    /// From this one.
    moving: Option<u64>,
    /// Fetch remotes, tag batches, or submodules that finished successfully.
    updated: usize,
    /// How much had come from the first one that failed.
    failed_at: Option<u64>,
    sent: Handed,
    arrived: bool,
    /// Files of the user change, and nothing may cut that off.
    settled: bool,
}

impl State {
    /// Bytes so far. They stay after everything was sent.
    pub fn bytes(&self) -> Option<u64> {
        match self.moving {
            None if self.moved == 0 => None,
            moving => Some(self.moved + moving.unwrap_or(0)),
        }
    }
}

impl Transfer {
    pub fn new(kind: Kind) -> Self {
        let now = Instant::now();
        Transfer {
            kind,
            state: Mutex::new(State {
                step: Step::Waiting,
                progress: None,
                peer: None,
                item: None,
                load: None,
                began: now,
                heard: now,
                end: None,
                moved: 0,
                moving: None,
                updated: 0,
                failed_at: None,
                sent: Handed::Nothing,
                arrived: false,
                // An update can change configuration and files within a single Git command.
                settled: kind == Kind::Submodule,
            }),
            stop: CancellationToken::new(),
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn state(&self) -> State {
        self.lock().clone()
    }

    // --- What Git and the workspace report ---------------------------------

    pub fn at(&self, step: Step) {
        self.lock().enter(step);
    }

    pub fn meets(&self, peer: Peer) {
        let mut state = self.lock();
        state.moved += state.moving.take().unwrap_or(0);
        state.sent = Handed::Nothing;
        state.peer = Some(peer);
    }

    pub fn updating(&self, item: Item) {
        let mut state = self.lock();
        state.moved += state.moving.take().unwrap_or(0);
        state.item = Some(item);
        state.enter(Step::Files);
    }

    /// The last remote, tag batch, or submodule finished successfully.
    pub fn is_updated(&self) {
        self.lock().updated += 1;
    }

    /// The others are still asked. What the user reads is about the first one.
    pub fn has_failed(&self) {
        let mut state = self.lock();
        let moving = state.moving.unwrap_or(0);
        state.failed_at.get_or_insert(moving);
    }

    /// With a hook, connecting belongs to what it does.
    pub fn connects(&self) {
        let mut state = self.lock();
        if state.step != Step::Hook {
            state.enter(Step::Connecting);
        }
    }

    pub fn carries(&self, load: Load) {
        self.lock().load = Some(load);
    }

    pub fn is_alive(&self) {
        self.lock().heard = Instant::now();
    }

    pub fn hear(&self, progress: Progress) {
        let mut state = self.lock();
        if let Some(step) = progress.step(self.kind) {
            state.enter(step);
            state.progress = Some(progress);
        }
        if matches!(progress.work, Work::Writing | Work::Receiving) {
            state.moving = progress.bytes.or(state.moving);
            // Counted after it was written.
            state.sent = match progress.total == Some(progress.done) {
                true => Handed::All,
                false => Handed::Part,
            };
        }
    }

    pub fn all_sent(&self) {
        let mut state = self.lock();
        state.sent = Handed::All;
        if self.kind.uploads() {
            state.enter(Step::Server);
        }
    }

    pub fn handed(&self) -> Handed {
        self.lock().sent
    }

    /// It was cut off, but it is there.
    pub fn has_arrived(&self) {
        self.lock().arrived = true;
    }

    /// From here on it can no longer be stopped. An error if the user has
    /// stopped it just before.
    pub fn settle(&self, step: Step) -> Result<()> {
        let mut state = self.lock();
        if self.stop.is_cancelled() {
            return Err(stopped());
        }
        state.settled = true;
        state.enter(step);
        Ok(())
    }

    pub fn finish(&self, result: &Result<()>) {
        let mut state = self.lock();
        let outcome = match result {
            Ok(()) if state.arrived => Outcome::Arrived,
            Ok(()) => Outcome::Done,
            Err(error) => match error.code {
                "transfer_stopped" => Outcome::Stopped,
                "push_unconfirmed" => Outcome::Unknown,
                _ => Outcome::Failed,
            },
        };
        let bytes = match outcome {
            Outcome::Done | Outcome::Arrived => None,
            Outcome::Stopped => state.moving,
            Outcome::Failed | Outcome::Unknown => state.failed_at.or(state.moving),
        };
        let updated = state.updated;
        state.end.get_or_insert(End {
            at: Instant::now(),
            outcome,
            error: result.as_ref().err().cloned(),
            bytes: bytes.filter(|bytes| *bytes > 0),
            updated,
        });
    }

    // --- Stopping ----------------------------------------------------------

    pub fn can_stop(&self) -> bool {
        self.lock().can_stop() && !self.is_stopping()
    }

    pub fn is_stopping(&self) -> bool {
        self.stop.is_cancelled()
    }

    /// False if it is too late. Asking twice does no harm.
    pub fn stop(&self) -> bool {
        // The lock is held, so that `settle` cannot come in between.
        let state = self.lock();
        let can = state.can_stop();
        if can {
            self.stop.cancel();
        }
        can
    }

    pub async fn stopped(&self) {
        self.stop.cancelled().await;
    }

    /// An error if the user has stopped it.
    pub fn go_on(&self) -> Result<()> {
        match self.is_stopping() {
            true => Err(stopped()),
            false => Ok(()),
        }
    }

    /// For work that only looks at something and can be given up at any time.
    pub async fn unless_stopped<T>(&self, work: impl Future<Output = Result<T>>) -> Result<T> {
        tokio::select! {
            result = work => result,
            () = self.stopped() => Err(stopped()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    fn enter(&mut self, step: Step) {
        self.heard = Instant::now();
        if self.step != step {
            self.step = step;
            self.progress = None;
        }
    }

    fn can_stop(&self) -> bool {
        self.end.is_none() && !self.settled && self.step != Step::Asking
    }

    /// Until now, or until it ended.
    pub fn ran_for(&self) -> Duration {
        let end = self.end.as_ref().map_or_else(Instant::now, |end| end.at);
        end.duration_since(self.began)
    }

    pub fn silent_for(&self) -> Duration {
        self.heard.elapsed()
    }
}

pub fn stopped() -> EngineError {
    EngineError::code("transfer_stopped")
}

#[cfg(test)]
mod tests;
