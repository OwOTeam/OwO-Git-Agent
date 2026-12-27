//! The desks: what everybody does, as stretches of time. A page only has to
//! look up a moment in them, so looking back shows the same as looking on
//! (ADR-0054). Nothing in here is guessed. What the records do not say has a
//! word of its own.
//!
//! All times in here are seconds since 1970.

mod beside;
mod doing;
pub mod events;
pub mod items;
pub mod lamp;
mod mark;
pub mod merges;
pub mod needs;
mod now;
pub mod outcome;
mod question;
mod spells;
pub mod stays;
mod turns;
mod watch;

use std::collections::BTreeMap;

use serde::Serialize;

use super::category::Category;
use super::presence::Presence;
use super::scene::Played;
pub use mark::Mark;
pub use now::{Known, OwnTask, follow};
pub use spells::spells;
pub use watch::watch;

/// After so many seconds without a sign of life in the middle of a step, it is
/// said. The agent may be waiting for a permission, which no record tells.
pub const SILENT: i64 = 180;
/// After so long, nobody can say any more that it goes on.
pub const LOST: i64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Working,
    /// Its command waits for others to end.
    InLine,
    /// Only the user can go on.
    YourTurn,
    Done,
    /// It rests, and something is left: steps, a question, or what its title says. Or it was stopped.
    Halted,
    Failed,
    Unclear,
}

/// What it does, for a sentence in the language of the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Doing {
    Thinks,
    Reads,
    /// Looks something up on the internet.
    LooksUp,
    Edits {
        path: String,
    },
    /// `note` is what the agent says about it. Empty if it says nothing.
    Runs {
        note: String,
        category: Category,
    },
    Calls {
        server: String,
        tool: String,
    },
    Loads {
        skill: String,
    },
    /// Hands work to a helper or to another conversation.
    HandsOut {
        title: String,
    },
    Tells {
        whom: Option<String>,
    },
    Plans,
    Uses {
        tool: String,
    },
    /// Has said its words, and waits until something in the background ends.
    WaitsFor {
        note: String,
        category: Option<Category>,
        count: usize,
    },
    /// Has said its words, and so many of its own are at work.
    Watches {
        count: usize,
    },
    /// Its command has not had its turn yet.
    Queues {
        note: String,
        category: Category,
    },
    Asks {
        text: String,
    },
    /// The user has to read its plan first.
    ShowsPlan,
    /// A task of this program wants a permission.
    WantsPermission,
    /// It has asked the user for a permission in its own terminal. Nothing has
    /// been heard of the step since, and the user may have answered.
    AskedYou {
        about: Box<Doing>,
    },
    /// Nothing has happened since then, in the middle of a step.
    Silent {
        since: i64,
    },
    /// The conversation is closed, or was left in the middle of a step.
    CutOff,
    Finished,
    /// Its last words were a question. If it was for the user, and an answer can
    /// still come, the state is `YourTurn`.
    Asked {
        text: String,
    },
    Left {
        steps: usize,
    },
    /// Nothing is left open by its words, but a mark in its title says that the
    /// work goes on.
    Unfinished,
    Stopped,
    Broke {
        why: Why,
        /// What failed. Empty if it has no name.
        what: String,
    },
}

/// Why something failed, as far as the records say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The plan or the credit is used up.
    Limit,
    Login,
    Space,
    /// The service of the model answered with an error.
    Service,
    /// Nothing more is known.
    Unknown,
}

impl Why {
    /// No agent can repair this. The user has to pay, sign in, or make room.
    pub fn is_for_user(self) -> bool {
        matches!(self, Why::Limit | Why::Login | Why::Space)
    }
}

/// A stretch of time in which nothing changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Spell {
    pub from: i64,
    /// `None` if it goes on.
    pub to: Option<i64>,
    pub state: State,
    pub doing: Doing,
    /// The step of its own task list.
    pub step: Option<String>,
    /// Steps that are done, and all of them. `None` without a list.
    pub steps: Option<(usize, usize)>,
}

impl Spell {
    /// A helper gives its question or plan to the one that sent it.
    /// Permissions still belong to whoever can grant them.
    pub fn answer_to_chief(&mut self) {
        if self.state != State::YourTurn {
            return;
        }
        match &self.doing {
            Doing::Asks { text } => self.doing = Doing::Asked { text: text.clone() },
            Doing::ShowsPlan => {}
            _ => return,
        }
        self.state = State::Halted;
    }
}

/// Everything about one actor that says what it does.
#[derive(Debug, Clone, Copy)]
pub struct Seat<'a> {
    pub played: &'a Played,
    /// Of a helper: how long its call went on, if it is known.
    pub call: Option<&'a super::Act>,
    /// As far as anybody can say. A helper has none of its own.
    pub presence: Presence,
    /// Commands that waited in the line of this program, by their act.
    pub stays: &'a BTreeMap<String, stays::Stay>,
    /// A task of this program that waits for a permission.
    pub wants_permission: bool,
    /// What the user or the agent has written in front of the title.
    pub mark: Mark,
    /// It works for whoever sent it, and gives its questions to that one.
    pub is_helper: bool,
    pub now: i64,
}

#[cfg(test)]
pub(crate) mod tests;
