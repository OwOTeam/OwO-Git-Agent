//! Where Claude Code, Codex and the Claude desktop app keep their data.

use std::path::PathBuf;

use owo_git_domain::board::Agent;

use crate::store::Home;

/// Where the agents keep their data.
#[derive(Debug, Clone, Default)]
pub(super) struct Places {
    pub claude: Option<PathBuf>,
    pub codex: Option<PathBuf>,
    /// Of the desktop app, which knows more about conversations of Claude Code.
    pub app: Option<PathBuf>,
}

/// Moves the folder of the desktop app, which has no variable of its own.
const APP: &str = "OWO_GIT_AGENT_CLAUDE_APP_DATA";

/// Where an agent keeps its settings and conversations.
pub(crate) fn folder_of(home: &Home, agent: Agent) -> Option<PathBuf> {
    Places::locate(home).of(agent)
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
    /// Where an agent keeps its conversations and what belongs to them.
    pub fn of(&self, agent: Agent) -> Option<PathBuf> {
        match agent {
            Agent::Claude => self.claude.clone(),
            Agent::Codex => self.codex.clone(),
        }
    }

    pub fn locate(home: &Home) -> Self {
        if home.isolated {
            // A test must never see the real conversations.
            return Places {
                claude: Some(home.data.join("agents/claude")),
                codex: Some(home.data.join("agents/codex")),
                app: Some(home.data.join("agents/claude-app")),
            };
        }
        let folders = directories::BaseDirs::new();
        let user = folders
            .as_ref()
            .map(|folders| folders.home_dir().to_path_buf());
        let moved = |variable: &str| {
            let moved = std::env::var_os(variable).filter(|value| !value.is_empty());
            moved.map(PathBuf::from)
        };
        // Both agents let people move their folder with a variable.
        let place = |variable: &str, name: &str| {
            moved(variable).or_else(|| user.as_ref().map(|user| user.join(name)))
        };
        // `~/.config`, `~/Library/Application Support` or `%APPDATA%`.
        let app = folders
            .as_ref()
            .map(|folders| folders.config_dir().join("Claude"));
        Places {
            claude: place("CLAUDE_CONFIG_DIR", ".claude"),
            codex: place("CODEX_HOME", ".codex"),
            app: moved(APP).or(app),
        }
    }
}
