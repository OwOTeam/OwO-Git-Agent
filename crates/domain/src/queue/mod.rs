//! Heavy work such as builds and tests waits here for its turn, so that
//! several conversations do not slow each other down.
//!
//! These are only the rules. Each waiting program looks at the line by itself
//! and starts its own command when the rules say so: nothing in here can be
//! run by somebody else.

mod kind;
mod options;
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
/// After so many seconds, counted while the computer is awake, a command goes on, but the others no longer wait for
/// it. Ending it could destroy the work of many hours, and one that hangs must
/// not stop everybody else.
pub const HOLDS: i64 = 2 * 60 * 60;
/// Whoever has waited for so long goes before the others of the same
/// importance. Otherwise short commands could keep a long one waiting for ever.
pub const LONG_WAIT: i64 = 2 * 60 * 60;
/// The file is not written again for less than this.
const CLOSE_ENOUGH: i64 = 30;

/// The first comes first.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Importance {
    /// The user has asked for exactly this. Only the user can say so: every
    /// agent believes that its own work is the most urgent.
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
    pub who: Who,
    pub importance: Importance,
    /// Seconds since 1970, as all times here.
    pub asked_at: i64,
    /// Seconds it had waited at `counted_at`. The clock alone cannot tell: the
    /// computer may have slept, or the line was paused.
    #[serde(default)]
    pub counted: i64,
    /// `None` as long as it is simply the time since `asked_at`.
    #[serde(default)]
    pub counted_at: Option<i64>,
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
    /// It still runs, but nobody waits for it any more. Somebody has to say so
    /// who has counted the time: after a night of sleep, or with a clock that
    /// was put forward, `started_at` says nothing about it.
    #[serde(default)]
    pub gave_way: bool,
    pub process: Option<Process>,
    #[serde(default)]
    pub cancelled: bool,
}

impl Ticket {
    pub fn runs(&self) -> bool {
        self.started_at.is_some()
    }

    /// Whether the others wait for its end.
    pub fn holds(&self) -> bool {
        self.runs() && !self.gave_way
    }

    fn waits(&self) -> bool {
        self.started_at.is_none() && !self.cancelled
    }

    fn can_start(&self) -> bool {
        self.waits() && !self.lacks_space
    }

    /// Seconds in which it could have had its turn. Not for a paused line.
    fn waited(&self, now: i64) -> i64 {
        // The clock can be put back meanwhile.
        self.counted + (now - self.counted_at.unwrap_or(self.asked_at)).max(0)
    }

    /// Seconds it will take, as far as known.
    fn length(&self) -> i64 {
        self.expected.unwrap_or(UNKNOWN).max(1)
    }
}

/// What to do for the one who asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Go,
    Wait,
    Cancelled,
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
        self.tickets.push(ticket);
        self.last_id
    }

    /// Pauses the line, or lets it go on. Nobody is let ahead meanwhile, so that
    /// time is no waiting: a long pause would put everybody in front.
    pub fn pause(&mut self, paused: bool, now: i64) {
        let stood = self.paused;
        for ticket in self.tickets.iter_mut().filter(|one| one.waits()) {
            if !stood {
                ticket.counted = ticket.waited(now);
            }
            ticket.counted_at = Some(now);
        }
        self.paused = paused;
    }

    /// The program that waits has counted for how long, and knows it better than
    /// the clock. Mostly both agree, and then nothing changes.
    pub fn count(&mut self, id: u64, waited: i64, now: i64) {
        if let Some(ticket) = self.change(id)
            && (ticket.waited(now) - waited).abs() > CLOSE_ENOUGH
        {
            ticket.counted = waited;
            ticket.counted_at = Some(now);
        }
    }

    pub fn find(&self, id: u64) -> Option<&Ticket> {
        self.tickets.iter().find(|ticket| ticket.id == id)
    }

    /// How many the others wait for.
    pub fn holding(&self) -> usize {
        self.tickets.iter().filter(|one| one.holds()).count()
    }

    /// It goes on, but the next one may start.
    pub fn give_way(&mut self, id: u64) {
        if let Some(ticket) = self.change(id) {
            ticket.gave_way = ticket.runs();
        }
    }

    /// How many others do the same. Once one of them has ended, its result may
    /// be good enough for the rest.
    pub fn twins(&self, id: u64) -> usize {
        let digest = self.find(id).map(|own| &own.digest);
        let same = |one: &&Ticket| one.id != id && Some(&one.digest) == digest;
        self.tickets.iter().filter(same).count()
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
        if own.cancelled {
            return Turn::Cancelled;
        }
        if own.runs() {
            return Turn::Go;
        }
        own.called_at = None;
        if self.paused || self.holding() >= at_once.max(1) {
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
            ticket.cancelled = true;
            true
        })
    }

    /// The user wants this one now, so it goes in front of all others. What
    /// runs is not interrupted for it.
    pub fn jump(&mut self, id: u64, now: i64) -> bool {
        // Two within the same second: the later one is still the first.
        let last = self.tickets.iter().filter_map(|other| other.jumped_at);
        let at = last.max().map_or(now, |last| now.max(last + 1));
        let ticket = self.change(id).filter(|ticket| ticket.waits());
        ticket.is_some_and(|ticket| {
            ticket.importance = Importance::Asked;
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
