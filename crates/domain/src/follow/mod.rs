//! What agents in the user's own terminal are doing right now, from the short
//! messages of their hooks (ADR-0060). The records of conversations say the
//! same some seconds later, and more. So whatever is not known here has no
//! word, and is not guessed.
//!
//! There is no place in these types for what somebody asked for, for a command,
//! for what is in a file, or for an answer. What cannot be held cannot get out.

mod live;
mod version;

use serde::{Deserialize, Serialize};

use crate::board::Agent;
use crate::git_command::Operation;
use crate::visits::tidy;
use crate::work::category::Category;
pub(crate) use live::SLACK;
pub use live::{Live, Now, PATIENCE, Seen};
pub use version::{is_new_enough, oldest, records_commands, version_in};

/// Longer ids are none.
const LONGEST_ID: usize = 200;
/// The longest path Linux knows.
const LONGEST_PATH: usize = 4096;
/// One patch can change many files. Nobody follows more of them.
const MOST_FILES: usize = 20;
/// Milliseconds. A clock that is further away than this is not believed.
const CLOCK: i64 = 60_000;

/// A conversation, or a helper that it has sent out.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Who {
    pub agent: Agent,
    pub talk: String,
    pub helper: Option<String>,
}

/// One message of a hook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub who: Who,
    /// Milliseconds since 1970, when the hook began. They can overtake each
    /// other on the way.
    pub at: i64,
    /// Where the agent works.
    pub folder: String,
    pub what: Happened,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Happened {
    /// Somebody wants something. The words stay with the agent.
    Asked,
    Began {
        id: String,
        deed: Deed,
    },
    Ended {
        id: String,
    },
    /// It is about to ask the user for a permission. Agents do not say for
    /// which step, and nobody says when the user has answered.
    Wants {
        deed: Deed,
    },
    HelperBegan,
    HelperEnded,
    /// It has said its words. So many things go on in the background.
    Rested {
        background: usize,
    },
    /// The user broke it off.
    Stopped,
    Broke {
        why: Reason,
    },
    /// The conversation was closed.
    Left,
}

/// What a tool does, as far as it matters for a page and a short sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Deed {
    Reads,
    /// Looks something up on the internet.
    LooksUp,
    Edits {
        files: Vec<File>,
    },
    /// A command. What it says is not told, only what kind of work it is.
    Runs {
        category: Category,
        /// What it changes with Git.
        operation: Option<Operation>,
    },
    Calls {
        server: String,
        tool: String,
    },
    Loads {
        skill: String,
    },
    HandsOut,
    Tells,
    Plans,
    /// Wants an answer from the user.
    Questions,
    /// The user has to read its plan first.
    ShowsPlan,
    Uses {
        tool: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// The work tree. `None` if nobody has looked yet, or if the file lies
    /// outside of the project.
    pub folder: Option<String>,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// The plan or the credit is used up.
    Limit,
    Login,
    /// The service of the model answered with an error.
    Service,
    Unknown,
}

impl Deed {
    /// The step itself is a question to the user.
    fn is_question(&self) -> bool {
        matches!(self, Deed::Questions | Deed::ShowsPlan)
    }

    /// Names come from outside, and are shown.
    fn tidied(self) -> Deed {
        let name = |name: String| tidy(&name).unwrap_or_default();
        match self {
            Deed::Calls { server, tool } => Deed::Calls {
                server: name(server),
                tool: name(tool),
            },
            Deed::Loads { skill } => Deed::Loads { skill: name(skill) },
            Deed::Uses { tool } => Deed::Uses { tool: name(tool) },
            Deed::Edits { mut files } => {
                files.retain(|file| file.path.len() <= LONGEST_PATH);
                files.truncate(MOST_FILES);
                Deed::Edits { files }
            }
            other => other,
        }
    }
}

impl Step {
    /// Every program of the user can send anything. `None` if it cannot be a
    /// message of a hook. `now` is in milliseconds.
    pub fn checked(mut self, now: i64) -> Option<Step> {
        if !self.has_ids() || self.folder.len() > LONGEST_PATH {
            return None;
        }
        // One from the future would make all that follow look too old.
        if (now - self.at).abs() > CLOCK {
            self.at = now;
        }
        self.what = match self.what {
            Happened::Began { id, deed } => Happened::Began {
                id,
                deed: deed.tidied(),
            },
            Happened::Wants { deed } => Happened::Wants {
                deed: deed.tidied(),
            },
            other => other,
        };
        Some(self)
    }

    fn has_ids(&self) -> bool {
        let step = match &self.what {
            Happened::Began { id, .. } | Happened::Ended { id } => Some(id),
            _ => None,
        };
        let ids = [Some(&self.who.talk), self.who.helper.as_ref(), step];
        ids.into_iter().flatten().all(|id| {
            let is_plain = id.chars().all(|letter| letter.is_ascii_graphic());
            !id.is_empty() && id.len() <= LONGEST_ID && is_plain
        })
    }
}

#[cfg(test)]
mod tests;
