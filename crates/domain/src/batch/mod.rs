//! Several pieces of work that belong together, in an order (ADR-0084). Each
//! one becomes an ordinary task. What has become of it is never written down
//! here: that follows from its task, see `standing`.

mod change;
mod order;
mod standing;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use change::{Draft, Refusal};
pub use order::Behind;
pub use standing::{End, Known, Obstacle, Standing, Why};

use crate::agent_model::AgentModel;
use crate::board::Agent;
use crate::model::ModelChoice;
use crate::task::{Check, Permission};

pub const MOST_ITEMS: usize = 8;
/// Tasks of one batch that may work at the same time.
pub const MOST_AT_ONCE: u32 = 5;
pub const USUAL_AT_ONCE: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

/// Who does it. With a route, a model behind an API or on this computer; the
/// agent then follows from the route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignee {
    pub agent: Agent,
    #[serde(default)]
    pub route: Option<ModelChoice>,
    /// `None` leaves it to the project and the settings.
    #[serde(default)]
    pub model: Option<AgentModel>,
}

/// The command that says whether an item is good. It runs programs, so one
/// that a model has suggested counts only after the user has seen it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    pub command: String,
    /// How often the agent may try again after a failure.
    pub rounds: u32,
    #[serde(default)]
    pub suggested: bool,
    /// Only a start can set this. What a page sends here does not count.
    #[serde(default)]
    pub seen: bool,
}

impl Proof {
    pub fn check(&self) -> Check {
        Check {
            command: self.command.clone(),
            rounds: self.rounds,
        }
    }

    pub fn is_unseen(&self) -> bool {
        self.suggested && !self.seen
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Stays the same when the list is sorted or others go.
    pub id: u32,
    pub title: String,
    #[serde(default)]
    pub what: String,
    #[serde(default)]
    pub done_when: String,
    /// Files and folders it will probably change, seen from the project.
    #[serde(default)]
    pub files: Vec<String>,
    /// The ones that the user wants to be done before.
    #[serde(default)]
    pub after: Vec<u32>,
    #[serde(default)]
    pub difficulty: Option<Difficulty>,
    pub who: Assignee,
    /// Why this one should do it.
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub check: Option<Proof>,
    /// Without it, the item stays in the list and is not done.
    #[serde(default = "yes")]
    pub chosen: bool,
}

impl Item {
    /// What the agent hears. The first line becomes the title of the task.
    pub fn words(&self) -> String {
        let mut text = self.title.clone();
        let mut add = |part: &str| {
            text.push_str("\n\n");
            text.push_str(part);
        };
        if !self.what.is_empty() {
            add(&self.what);
        }
        if !self.done_when.is_empty() {
            add(&format!("It is done when:\n{}", self.done_when));
        }
        if !self.files.is_empty() {
            let files = self.files.join("\n- ");
            add(&format!("Files that will probably change:\n- {files}"));
        }
        add("This is one part of a larger piece of work. Do only this part: others do the rest.");
        text
    }
}

/// What was settled when the user pressed "start". Later changes of the
/// settings do not reach an item that has not begun yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixed {
    pub model: AgentModel,
    /// For a route: what the user has agreed to, in the words of its preview.
    #[serde(default)]
    pub receipts: Vec<String>,
}

/// The task was accepted. That only puts its work on a branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Taken {
    /// The end of the branch. `None` if the task has changed nothing.
    pub commit: Option<String>,
}

/// The program was closed while an item was beginning.
const START_UNKNOWN: &str = "batch_start_unknown";

/// Why an item could not begin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Problem {
    pub code: String,
    pub detail: String,
}

/// What cannot be read from the task of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Course {
    /// The user has started just this one. It waits for no other.
    pub asked: bool,
    pub fixed: Option<Fixed>,
    /// Written down before the task is made, so that nobody makes a second one.
    pub starting: bool,
    pub task: Option<String>,
    pub taken: Option<Taken>,
    pub problem: Option<Problem>,
}

impl Course {
    /// Maybe it has a task that nobody knows about.
    fn is_doubtful(&self) -> bool {
        let problem = self.problem.as_ref();
        problem.is_some_and(|problem| problem.code == START_UNKNOWN)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    New,
    /// One item follows the other by itself.
    Going,
    /// The user has stopped all of it.
    Stopped,
    /// The program was closed meanwhile.
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub id: String,
    /// Goes up with every change by the user, so an old page is noticed.
    pub version: u64,
    pub title: String,
    /// What the user wanted, before it became several items.
    pub request: String,
    pub permission: Permission,
    pub push: bool,
    pub at_once: u32,
    pub phase: Phase,
    pub items: Vec<Item>,
    pub courses: BTreeMap<u32, Course>,
    pub created_at: String,
    pub updated_at: String,
}

impl Batch {
    pub fn item(&self, id: u32) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn course(&mut self, id: u32) -> &mut Course {
        self.courses.entry(id).or_default()
    }

    /// Nothing follows by itself any more. Items that are just beginning are
    /// left to whoever makes their tasks.
    pub fn halt(&mut self) {
        self.phase = Phase::Stopped;
        for course in self.courses.values_mut() {
            course.asked = false;
        }
    }

    /// After the program was closed, the user decides whether it goes on.
    /// Returns whether anything is different now.
    pub fn interrupt(&mut self) -> bool {
        let before = self.clone();
        if self.phase == Phase::Going {
            self.phase = Phase::Interrupted;
        }
        for course in self.courses.values_mut() {
            if course.asked && self.phase == Phase::New {
                self.phase = Phase::Interrupted;
            }
            course.asked = false;
            if course.starting {
                course.starting = false;
                // Maybe there is a task all the same, so nobody makes another.
                course.problem = Some(Problem {
                    code: START_UNKNOWN.to_owned(),
                    detail: String::new(),
                });
            }
        }
        *self != before
    }
}
