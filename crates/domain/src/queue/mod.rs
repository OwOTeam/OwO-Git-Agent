//! Heavy work such as builds and tests waits here for its turn, so that
//! several conversations do not slow each other down.
//!
//! These are only the rules. Each waiting program looks at the line by itself
//! and starts its own command when the rules say so: nothing in here can be
//! run by somebody else.

mod kind;
mod order;
mod record;
mod shown;
mod space;
mod surroundings;

use serde::{Deserialize, Serialize};

pub use kind::{Kind, is_quick, kind};
pub use order::{Outlook, outlook, places};
pub use record::{End, Run, expected, passed_before, worth_repeating};
pub use shown::shown;
pub use space::{Bytes, NOTHING_LEFT, left_of_share, needed};
pub use surroundings::matters;

/// So many of the last runs count. Older ones say little: the project has
/// grown since, or the computer is another one.
const COUNTED: usize = 5;

/// For a command that has never run here. Rather too long: a command that is
/// taken for a short one would push in front of the others.
pub const UNKNOWN: i64 = 10 * 60;
/// Whoever is called and does not come has been halted, for example with
/// Ctrl+Z. The others go on meanwhile.
const PATIENCE: i64 = 15;

/// The first comes first.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Importance {
    /// The user has asked for exactly this.
    Asked,
    /// Others cannot go on without it.
    Blocking,
    #[default]
    Normal,
    /// Whenever nothing else is waiting.
    Later,
}

/// Who typed the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    Terminal,
    Claude,
    Codex,
    /// The check after a task of this program.
    Check,
}

/// Why a command does not run, or does not go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    Cancelled,
    /// The same command was asked for again, for a newer commit.
    Outdated,
}

/// A running command, told apart from a later one with the same number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    pub id: u32,
    /// As the system writes it. Only compared, never read.
    pub started: String,
}

/// One command in the line. It has no secrets in it, and not enough to run it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub id: u64,
    /// For people: without secrets, and cut off. See `shown`.
    pub command: String,
    /// The same for the same command in the same repository.
    pub digest: String,
    pub project: String,
    /// The work tree.
    pub folder: String,
    pub branch: Option<String>,
    pub commit: Option<String>,
    pub who: Who,
    pub importance: Importance,
    /// Seconds since 1970, as all times here.
    pub asked_at: i64,
    /// Seconds. `None` if it has never run.
    pub expected: Option<i64>,
    /// The user has put it in front of all others.
    pub jumped_at: Option<i64>,
    /// It could start, but has not come yet.
    pub called_at: Option<i64>,
    /// It was its turn, but the disk is too full. Others go on meanwhile.
    #[serde(default)]
    pub lacks_space: bool,
    /// So much it will write, as far as known.
    #[serde(default)]
    pub needs: Bytes,
    pub started_at: Option<i64>,
    pub process: Option<Process>,
    pub stop: Option<Stop>,
}

impl Ticket {
    pub fn runs(&self) -> bool {
        self.started_at.is_some()
    }

    fn waits(&self) -> bool {
        self.started_at.is_none() && self.stop.is_none()
    }

    fn can_start(&self) -> bool {
        self.waits() && !self.lacks_space
    }

    /// Seconds it will take, as far as known.
    fn length(&self) -> i64 {
        self.expected.unwrap_or(UNKNOWN).max(1)
    }

    /// Whether the same line of work has moved on since.
    fn is_outdated_by(&self, newer: &Ticket) -> bool {
        self.folder == newer.folder
            && self.digest == newer.digest
            && self.commit.is_some()
            && newer.commit.is_some()
            && self.commit != newer.commit
    }
}

/// What to do for the one who asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Go,
    Wait,
    Stop(Stop),
    /// The line does not know this ticket.
    Lost,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    last_id: u64,
    /// What runs goes on, but nothing new starts.
    pub paused: bool,
    /// How many the user wants to run side by side. 0 if never said.
    #[serde(default)]
    pub at_once: usize,
    pub tickets: Vec<Ticket>,
}

impl Queue {
    /// Puts a command into the line and returns its number.
    pub fn enter(&mut self, mut ticket: Ticket) -> u64 {
        self.last_id += 1;
        ticket.id = self.last_id;
        for old in &mut self.tickets {
            if old.waits() && old.is_outdated_by(&ticket) {
                old.stop = Some(Stop::Outdated);
                // Whoever commits often does not lose the place by it.
                ticket.asked_at = ticket.asked_at.min(old.asked_at);
                ticket.jumped_at = ticket.jumped_at.max(old.jumped_at);
                ticket.importance = ticket.importance.min(old.importance);
            }
        }
        self.tickets.push(ticket);
        self.last_id
    }

    pub fn find(&self, id: u64) -> Option<&Ticket> {
        self.tickets.iter().find(|ticket| ticket.id == id)
    }

    fn change(&mut self, id: u64) -> Option<&mut Ticket> {
        self.tickets.iter_mut().find(|ticket| ticket.id == id)
    }

    /// Each waiting program calls this again and again. With `Go`, its command
    /// counts as running from now on.
    pub fn visit(&mut self, id: u64, now: i64, at_once: usize) -> Turn {
        let Some(own) = self.change(id) else {
            return Turn::Lost;
        };
        if let Some(stop) = own.stop {
            return Turn::Stop(stop);
        }
        if own.runs() {
            return Turn::Go;
        }
        own.called_at = None;
        let running = self.tickets.iter().filter(|ticket| ticket.runs()).count();
        if self.paused || running >= at_once.max(1) {
            return Turn::Wait;
        }
        let here = self.tickets.iter().filter(|ticket| {
            let missed = |called| now - called > PATIENCE;
            ticket.can_start() && !ticket.called_at.is_some_and(missed)
        });
        let next = order::first(here, now).map(|ticket| ticket.id);
        let Some(next) = next.and_then(|next| self.change(next)) else {
            return Turn::Wait;
        };
        if next.id == id {
            next.started_at = Some(now);
            return Turn::Go;
        }
        next.called_at.get_or_insert(now);
        Turn::Wait
    }

    /// The program that waits, or whose command runs, sees this and ends it.
    /// Returns whether there is such a ticket.
    pub fn cancel(&mut self, id: u64) -> bool {
        let ticket = self.change(id);
        ticket.is_some_and(|ticket| {
            ticket.stop.get_or_insert(Stop::Cancelled);
            true
        })
    }

    /// In front of all others. What runs is not interrupted for it.
    pub fn jump(&mut self, id: u64, now: i64) -> bool {
        // Two within the same second: the later one is still the first.
        let last = self.tickets.iter().filter_map(|other| other.jumped_at);
        let at = last.max().map_or(now, |last| now.max(last + 1));
        let ticket = self.change(id).filter(|ticket| ticket.waits());
        ticket.is_some_and(|ticket| {
            ticket.jumped_at = Some(at);
            true
        })
    }

    /// What the others that run may still write, at most.
    pub fn claimed(&self, id: u64) -> Bytes {
        let others = self.tickets.iter().filter(|one| one.runs() && one.id != id);
        others.fold(Bytes::default(), |sum, one| sum.plus(one.needs))
    }

    /// It got its turn, but there is no room for its files. It keeps the time
    /// it has waited.
    pub fn step_back(&mut self, id: u64) {
        if let Some(ticket) = self.change(id) {
            ticket.started_at = None;
            ticket.lacks_space = true;
        }
    }

    pub fn has_space(&mut self, id: u64) {
        if let Some(ticket) = self.change(id) {
            ticket.lacks_space = false;
        }
    }

    /// The place is free for the next one.
    pub fn leave(&mut self, id: u64) {
        self.tickets.retain(|ticket| ticket.id != id);
    }

    pub fn note_process(&mut self, id: u64, process: Process) {
        if let Some(ticket) = self.change(id) {
            ticket.process = Some(process);
        }
    }
}

#[cfg(test)]
mod tests;
