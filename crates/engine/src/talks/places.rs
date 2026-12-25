//! Where Claude Code and Codex keep their settings and conversations.

use std::path::PathBuf;

use owo_git_domain::board::Agent;

use crate::store::Home;

/// Where the agents keep their data.
#[derive(Debug, Clone, Default)]
pub(super) struct Places {
    pub claude: Option<PathBuf>,
    pub codex: Option<PathBuf>,
}

/// Where an agent keeps its settings and conversations.
pub(crate) fn folder_of(home: &Home, agent: Agent) -> Option<PathBuf> {
    let places = Places::locate(home);
    match agent {
        Agent::Claude => places.claude,
        Agent::Codex => places.codex,
    }
}

/// Where Claude Code keeps its MCP servers. Without the variable, the file is
/// beside its folder and not in it.
pub(crate) fn claude_settings(home: &Home) -> Option<PathBuf> {
    let folder = Places::locate(home).claude?;
    let is_moved = std::env::var_os("CLAUDE_CONFIG_DIR").is_some_and(|value| !value.is_empty());
    if home.isolated || is_moved {
        return Some(folder.join(".claude.json"));
    }
    Some(folder.parent()?.join(".claude.json"))
}

impl Places {
    pub fn locate(home: &Home) -> Self {
        if home.isolated {
            // A test must never see the real conversations.
            return Places {
                claude: Some(home.data.join("agents/claude")),
                codex: Some(home.data.join("agents/codex")),
            };
        }
        let user = directories::BaseDirs::new().map(|folders| folders.home_dir().to_path_buf());
        // Both agents let people move their folder with a variable.
        let place = |variable: &str, name: &str| {
            let moved = std::env::var_os(variable).filter(|value| !value.is_empty());
            moved
                .map(PathBuf::from)
                .or_else(|| user.as_ref().map(|user| user.join(name)))
        };
        Places {
            claude: place("CLAUDE_CONFIG_DIR", ".claude"),
            codex: place("CODEX_HOME", ".codex"),
        }
    }
}
