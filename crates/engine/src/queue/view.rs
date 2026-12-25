//! The line as the interfaces show it.

use owo_git_domain::queue::{Importance, Run, Ticket, Who};
use serde::Serialize;

use super::{Line, now};
use crate::error::{EngineError, Result};

/// More than this at once helps nobody.
const MOST_PLACES: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct View {
    pub paused: bool,
    /// As the user wants it. The computer can be too small for it.
    pub places: usize,
    /// What runs, and then the others in the order in which they start.
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub id: u64,
    /// Without secrets, and cut if it is long. Nobody can run it.
    pub command: String,
    pub project: String,
    pub folder: String,
    pub branch: Option<String>,
    pub who: Who,
    pub importance: Importance,
    pub state: State,
    /// Seconds since it was asked for.
    pub waited: i64,
    /// Seconds since it started. All of them are lengths and not times: the
    /// clock of whoever looks can be another one.
    pub ran: Option<i64>,
    /// Seconds it will take, if it has run before.
    pub expected: Option<i64>,
    /// How many are before it.
    pub ahead: usize,
    /// Seconds. `None` if nobody can tell.
    pub starts_in: Option<i64>,
    /// It has waited for two hours, so it goes before the others of the same
    /// importance.
    pub overdue: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    /// It runs for so long that the others no longer wait for it.
    GaveWay,
    /// Somebody has taken it out, but it has not noticed yet.
    Ending,
    Waiting,
    LacksSpace,
}

impl Line {
    pub fn view(&self) -> Result<View> {
        let (queue, outlook) = self.look()?;
        let now = now();
        let running = queue.tickets.iter().filter(|ticket| ticket.runs());
        let mut entries: Vec<Entry> = running
            .map(|ticket| match ticket.gave_way {
                true => Entry::of(ticket, State::GaveWay, now),
                false => Entry::of(ticket, State::Running, now),
            })
            .collect();
        for one in outlook {
            let Some(ticket) = queue.find(one.id) else {
                continue;
            };
            let state = match ticket.lacks_space {
                true => State::LacksSpace,
                false => State::Waiting,
            };
            entries.push(Entry {
                ahead: one.ahead,
                starts_in: one.starts_in,
                overdue: one.overdue,
                ..Entry::of(ticket, state, now)
            });
        }
        Ok(View {
            paused: queue.paused,
            places: queue.at_once.max(1),
            entries,
        })
    }

    /// Everything that ran since a moment, oldest first.
    pub fn runs_since(&self, from: i64) -> Result<Vec<Run>> {
        self.runs_of_all()
            .between(from, now() + 1, |run: &Run| run.at)
    }

    pub fn set(&self, paused: bool, places: usize) -> Result<()> {
        if !(1..=MOST_PLACES).contains(&places) {
            return Err(EngineError::new("bad_request", "places"));
        }
        self.change(|queue| {
            queue.pause(paused, now());
            queue.at_once = places;
            Ok(())
        })
    }
}

impl Entry {
    fn of(ticket: &Ticket, state: State, now: i64) -> Self {
        let ticket = ticket.clone();
        Entry {
            id: ticket.id,
            command: ticket.command,
            project: ticket.project,
            folder: ticket.folder,
            branch: ticket.branch,
            who: ticket.who,
            importance: ticket.importance,
            state: match ticket.cancelled {
                true => State::Ending,
                false => state,
            },
            waited: (now - ticket.asked_at).max(0),
            ran: ticket.started_at.map(|started| (now - started).max(0)),
            expected: ticket.expected,
            ahead: 0,
            starts_in: None,
            overdue: false,
        }
    }
}
