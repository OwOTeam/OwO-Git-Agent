//! What the model behind "Ask AI" did for an answer, and what it asks first.

mod context;

pub use context::ContextBreakdown;

use serde::{Deserialize, Serialize};

use crate::git_command::Operation;
use crate::rehearsal::Rehearsal;
use crate::task::Outcome;

/// Something it looked up or did. Shown with the answer, so that everybody
/// can see where a statement comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Used {
    pub tool: String,
    /// The file, the words that were searched, or the command.
    pub about: String,
    /// Name of the MCP server it belongs to. `None` for the own tools.
    pub server: Option<String>,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Question {
    /// The first use of a tool of a server the user has added.
    Tool {
        server: String,
        tool: String,
        /// What is sent to it.
        about: String,
    },
    /// A command of Git. Asked about every time.
    Git {
        operation: Operation,
        command: String,
        /// `None` if the user does not want to see it.
        rehearsal: Option<Box<Rehearsal>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    No,
    Once,
    /// Also from now on. Only for tools.
    Always,
}
