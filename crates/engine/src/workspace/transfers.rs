//! Transfers the user has asked for. They are only kept in
//! memory, so that a window opened later sees it, too, and can stop it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use owo_git_domain::transfer::{Kind, Step};
use serde::Serialize;

use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::transfer::{Item, Load, Outcome, Peer, Transfer};

/// Long enough for a window that was closed and is opened again.
const KEPT: Duration = Duration::from_secs(60);

pub(super) struct Transfers {
    last: AtomicU64,
    all: Mutex<Vec<Entry>>,
}

/// A window remembers which results it has shown, also when the program was
/// started again. So the numbers go on from the time, and none comes twice.
impl Default for Transfers {
    fn default() -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let start = now.map_or(0, |passed| passed.as_millis());
        Self {
            last: AtomicU64::new(u64::try_from(start).unwrap_or(0)),
            all: Mutex::default(),
        }
    }
}

#[derive(Clone)]
struct Entry {
    id: u64,
    project: String,
    rehearsal: bool,
    transfer: Arc<Transfer>,
}

/// All times are in seconds, so no clock has to be right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TransferView {
    pub id: u64,
    /// The project, or a further folder of one.
    pub project: String,
    pub kind: Kind,
    /// Only the trial before the question, so nothing is sent yet.
    pub rehearsal: bool,
    pub step: Step,
    /// Objects of this step. `None` if Git does not say it.
    pub done: Option<u64>,
    pub total: Option<u64>,
    /// So far, also after everything was sent.
    pub bytes: Option<u64>,
    /// Bytes in a second.
    pub speed: Option<u64>,
    /// What there is to send at most. An estimate, and `None` if it takes
    /// long to find out.
    pub load: Option<Load>,
    pub remote: Option<Peer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<Item>,
    pub running: u64,
    /// Since the last sign of life.
    pub silent: u64,
    pub can_stop: bool,
    /// The user has stopped it, and it is just ending.
    pub stopping: bool,
    pub end: Option<EndView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndView {
    pub outcome: Outcome,
    pub ago: u64,
    pub error: Option<&'static str>,
    /// In the words of Git.
    pub detail: String,
    /// Only from or to the remote at which it ended early.
    pub bytes: Option<u64>,
    /// Fetch remotes, tag batches, or submodules that finished successfully.
    pub updated: usize,
}

/// Belongs to whoever carries it out. If that is given up, the entry goes.
pub(super) struct Underway<'a> {
    list: &'a Transfers,
    entry: Entry,
}

impl Transfers {
    pub fn begin(&self, project: &str, kind: Kind, rehearsal: bool) -> Underway<'_> {
        let entry = Entry {
            id: self.last.fetch_add(1, Ordering::Relaxed) + 1,
            project: project.to_owned(),
            rehearsal,
            transfer: Arc::new(Transfer::new(kind)),
        };
        lock(&self.all).push(entry.clone());
        Underway { list: self, entry }
    }

    /// Without those that ended a while ago.
    fn current(&self) -> Vec<Entry> {
        let mut all = lock(&self.all);
        all.retain(|entry| {
            let end = entry.transfer.state().end;
            end.is_none_or(|end| end.at.elapsed() < KEPT)
        });
        all.clone()
    }

    fn forget(&self, id: u64) {
        lock(&self.all).retain(|entry| entry.id != id);
    }
}

impl Underway<'_> {
    pub fn handle(&self) -> &Arc<Transfer> {
        &self.entry.transfer
    }

    /// Nobody needs to hear that a trial went well: the question follows.
    pub fn finish<T>(self, result: Result<T>) -> Result<T> {
        if result.is_err() || !self.entry.rehearsal {
            let seen = result.as_ref().map(|_| ()).map_err(Clone::clone);
            self.entry.transfer.finish(&seen);
        }
        result
    }
}

impl Drop for Underway<'_> {
    fn drop(&mut self) {
        if self.entry.transfer.state().end.is_none() {
            self.list.forget(self.entry.id);
        }
    }
}

impl Workspace {
    /// The oldest first.
    pub fn transfers(&self) -> Vec<TransferView> {
        self.transfers.current().iter().map(view).collect()
    }

    /// Ends Git with everything it has started. Whoever waits for the
    /// operation hears what has become of it.
    pub fn stop_transfer(&self, id: u64) -> Result<()> {
        let all = self.transfers.current();
        let found = all.iter().find(|entry| entry.id == id);
        match found.is_some_and(|entry| entry.transfer.stop()) {
            true => Ok(()),
            false => Err(EngineError::code("transfer_settled")),
        }
    }

    /// Whether something is going on in a project or one of its folders.
    pub(super) fn is_transferring(&self, project: &str) -> bool {
        let all = self.transfers.current();
        all.iter().any(|entry| {
            let owner = self.project(&entry.project);
            entry.transfer.state().end.is_none() && owner.is_ok_and(|owner| owner.id == project)
        })
    }
}

fn view(entry: &Entry) -> TransferView {
    let transfer = &entry.transfer;
    let state = transfer.state();
    let progress = state.progress;
    TransferView {
        id: entry.id,
        project: entry.project.clone(),
        kind: transfer.kind(),
        rehearsal: entry.rehearsal,
        step: state.step,
        done: progress.map(|progress| progress.done),
        total: progress.and_then(|progress| progress.total),
        bytes: state.bytes(),
        speed: progress.and_then(|progress| progress.speed),
        running: state.ran_for().as_secs(),
        silent: state.silent_for().as_secs(),
        can_stop: transfer.can_stop(),
        stopping: transfer.is_stopping() && state.end.is_none(),
        load: state.load,
        remote: state.peer,
        item: state.item,
        end: state.end.map(|end| EndView {
            outcome: end.outcome,
            ago: end.at.elapsed().as_secs(),
            bytes: end.bytes,
            updated: end.updated,
            error: end.error.as_ref().map(|error| error.code),
            detail: end.error.map(|error| error.detail).unwrap_or_default(),
        }),
    }
}
