//! Programs the user can connect or inspect beside the two task agents.
//! Kept apart from `domain::board::Agent`, which is stored in files read by
//! older versions.

use owo_git_domain::board::Agent;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Program {
    Claude,
    Codex,
    Antigravity,
}

impl Program {
    pub const fn id(self) -> &'static str {
        match self {
            Program::Claude => "claude",
            Program::Codex => "codex",
            Program::Antigravity => "antigravity",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Program::Claude => "Claude Code",
            Program::Codex => "Codex",
            Program::Antigravity => "Antigravity",
        }
    }

    pub const fn as_agent(self) -> Option<Agent> {
        match self {
            Program::Claude => Some(Agent::Claude),
            Program::Codex => Some(Agent::Codex),
            Program::Antigravity => None,
        }
    }
}

impl From<Agent> for Program {
    fn from(agent: Agent) -> Self {
        match agent {
            Agent::Claude => Program::Claude,
            Agent::Codex => Program::Codex,
        }
    }
}
