//! An agent in the user's own terminal runs a line with Git in it. Its hook
//! holds the line until the user has seen what it does and has decided
//! (ADR-0072). Here is what the hook and the service say to each other.

use serde::{Deserialize, Serialize};

use crate::board::Agent;
use crate::follow::Who;
use crate::git_command::{Operation, Shell};
use crate::requests::HELD;

/// Seconds after which the hook itself says no, if the service is there but has
/// not answered. After a yes, it still needs time to look again and to save.
pub const LAST_WORD: u64 = HELD + 40;
/// Seconds until the agent stops the hook. It would run the line then, so this
/// must never come first.
pub const HOOK_LIMIT: u64 = LAST_WORD + 20;
/// Letters of a message that nobody could read, for showing it.
const SHOWN_LETTERS: usize = 2_000;

/// Tools of the agents that run a line, and who reads it.
pub fn shell_of(agent: Agent, tool: &str, on_windows: bool) -> Option<Shell> {
    match tool {
        // Codex has this one name for whatever reads the line, and there it is
        // PowerShell unless the user has changed it.
        "Bash" if on_windows && agent == Agent::Codex => Some(Shell::PowerShell),
        "Bash" | "Monitor" => Some(Shell::Posix),
        "PowerShell" => Some(Shell::PowerShell),
        _ => None,
    }
}

/// A line that waits. It goes to the service and is kept nowhere.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
    pub who: Who,
    /// Where the line begins.
    pub folder: String,
    pub line: String,
    pub shell: Shell,
}

impl Held {
    /// What an agent has sent could not be read, or not what stands in it. The
    /// user is asked about it all the same.
    pub fn unread(who: Who, folder: String, message: &str) -> Self {
        Held {
            who,
            folder,
            line: message.chars().take(SHOWN_LETTERS).collect(),
            shell: Shell::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum Verdict {
    /// The user has agreed, and has seen everything that the line does.
    Go,
    /// The user has agreed, but the line does more than they could see. The agent
    /// goes on by its own rules.
    Partly,
    /// The reason is for the agent.
    No { reason: String },
    /// It is about no project in which the user wants to be asked.
    Free,
}

/// A line that ran without a question, because this program was closed or
/// something in it did not work. Only what it did, not what it said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Missed {
    /// Seconds since 1970.
    pub at: i64,
    pub agent: Agent,
    /// Id of the project. `None` if nobody knows where it ran.
    pub project: Option<String>,
    pub operations: Vec<Operation>,
    /// There was no more room in the list: what came after this is missing.
    #[serde(default)]
    pub full: bool,
}

/// The one a question is named after: a push reaches others, and staging is
/// only the way to something else. Otherwise the last one.
pub fn weightiest(operations: &[Operation]) -> Operation {
    let weight = |operation: &Operation| match operation {
        Operation::Push => 2,
        Operation::Stage | Operation::Fetch => 0,
        _ => 1,
    };
    let found = operations.iter().copied().max_by_key(weight);
    found.unwrap_or(Operation::Other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_named_after_what_matters_most() {
        use Operation::{Commit, Fetch, Push, Rebase, Stage, Tag};
        for (operations, expected) in [
            (&[Stage, Commit][..], Commit),
            (&[Stage, Commit, Push, Tag], Push),
            (&[Fetch, Rebase], Rebase),
            (&[Commit, Tag], Tag),
            (&[Stage], Stage),
            (&[], Operation::Other),
        ] {
            assert_eq!(weightiest(operations), expected);
        }
    }

    #[test]
    fn the_hook_answers_before_the_agent_gives_up() {
        const { assert!(HELD < LAST_WORD && LAST_WORD < HOOK_LIMIT) };
        let of = |agent, on_windows| shell_of(agent, "Bash", on_windows);
        assert_eq!(of(Agent::Claude, true), Some(Shell::Posix));
        assert_eq!(of(Agent::Codex, false), Some(Shell::Posix));
        assert_eq!(of(Agent::Codex, true), Some(Shell::PowerShell));
        assert_eq!(shell_of(Agent::Claude, "Read", false), None);
    }
}
