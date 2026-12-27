//! Where each agent keeps its skills. Checked against the documentation and
//! source code of the agents on 2026-12-24; adding an agent is adding a row.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// Which settings file of an agent turns a skill off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// `skillOverrides` of Claude Code: a map from name to mode.
    Overrides {
        user: &'static str,
        /// Personal file first, then the one shared through Git.
        project: [&'static str; 2],
    },
    /// A JSON list of names that are off.
    JsonList {
        keys: &'static [&'static str],
        user: &'static str,
        project: &'static str,
    },
    /// `[[skills.config]]` of Codex.
    CodexConfig { user: &'static str },
    /// `[skills] disabled = []` of Grok.
    TomlList { user: &'static str },
    /// The agent documents no switch, or one this program does not write.
    None,
}

pub struct Agent {
    pub id: &'static str,
    pub name: &'static str,
    /// Presence of any of these in the home folder shows that the agent is in use.
    pub signs: &'static [&'static str],
    pub user_folders: &'static [&'static str],
    pub project_folders: &'static [&'static str],
    /// Skills that came with the agent.
    pub system_folders: &'static [&'static str],
    /// Whether symlinks in a project's skill folders that point outside the
    /// project are seen by the agent.
    pub follows_outside_project_links: bool,
    pub switch: Switch,
}

/// Paths are relative to the home folder or the project.
pub const AGENTS: &[Agent] = &[
    Agent {
        id: "claude",
        name: "Claude Code",
        signs: &[".claude"],
        user_folders: &[".claude/skills"],
        project_folders: &[".claude/skills"],
        system_folders: &[],
        follows_outside_project_links: true,
        switch: Switch::Overrides {
            user: ".claude/settings.json",
            project: [".claude/settings.local.json", ".claude/settings.json"],
        },
    },
    Agent {
        id: "codex",
        name: "Codex",
        signs: &[".codex"],
        user_folders: &[".agents/skills", ".codex/skills"],
        project_folders: &[".agents/skills", ".codex/skills"],
        system_folders: &[".codex/skills/.system"],
        follows_outside_project_links: true,
        switch: Switch::CodexConfig {
            user: ".codex/config.toml",
        },
    },
    Agent {
        id: "copilot",
        name: "GitHub Copilot CLI",
        signs: &[".copilot"],
        user_folders: &[".copilot/skills", ".agents/skills"],
        project_folders: &[".github/skills", ".agents/skills", ".claude/skills"],
        system_folders: &[],
        follows_outside_project_links: true,
        switch: Switch::JsonList {
            keys: &["disabledSkills"],
            user: ".copilot/settings.json",
            project: ".github/copilot/settings.json",
        },
    },
    // Shares `~/.gemini` with Antigravity, so only its own files count as signs.
    Agent {
        id: "gemini",
        name: "Gemini CLI",
        signs: &[
            ".gemini/settings.json",
            ".gemini/oauth_creds.json",
            ".gemini/google_accounts.json",
            ".gemini/trustedFolders.json",
            // Antigravity does not read it. Whoever has skills there wants to see them.
            ".gemini/skills",
        ],
        user_folders: &[".gemini/skills", ".agents/skills"],
        project_folders: &[".gemini/skills", ".agents/skills"],
        system_folders: &[],
        follows_outside_project_links: true,
        switch: Switch::JsonList {
            keys: &["skills", "disabled"],
            user: ".gemini/settings.json",
            project: ".gemini/settings.json",
        },
    },
    // Desktop App and CLI share `~/.gemini/config`. Checked 2026-12-27.
    // Project-level switches go into `.agents/skills.json`, which is in Git.
    Agent {
        id: "antigravity",
        name: "Antigravity",
        signs: &[
            ".gemini/config",
            ".gemini/antigravity",
            ".gemini/antigravity-cli",
        ],
        user_folders: &[".gemini/config/skills", ".agents/skills"],
        project_folders: &[".agents/skills"],
        system_folders: &[],
        // Verified with agy 1.6.4 on 2026-12-27: project links pointing outside
        // the project are ignored, while global `~/.agents/skills` links work.
        follows_outside_project_links: false,
        switch: Switch::JsonList {
            keys: &["exclude"],
            user: ".gemini/config/skills.json",
            project: ".agents/skills.json",
        },
    },
    Agent {
        id: "grok",
        name: "Grok",
        signs: &[".grok"],
        user_folders: &[".grok/skills", ".agents/skills", ".claude/skills"],
        project_folders: &[".grok/skills"],
        system_folders: &[],
        follows_outside_project_links: true,
        switch: Switch::TomlList {
            user: ".grok/config.toml",
        },
    },
    Agent {
        id: "cursor",
        name: "Cursor",
        signs: &[".cursor"],
        user_folders: &[".cursor/skills", ".agents/skills"],
        project_folders: &[
            ".cursor/skills",
            ".agents/skills",
            ".claude/skills",
            ".codex/skills",
        ],
        system_folders: &[],
        follows_outside_project_links: true,
        switch: Switch::None,
    },
    // Has rules in a JSON file with comments, which would be lost by writing.
    Agent {
        id: "opencode",
        name: "OpenCode",
        signs: &[".config/opencode"],
        user_folders: &[
            ".config/opencode/skills",
            ".claude/skills",
            ".agents/skills",
        ],
        project_folders: &[".opencode/skills", ".claude/skills", ".agents/skills"],
        system_folders: &[],
        follows_outside_project_links: true,
        switch: Switch::None,
    },
];

pub fn find_agent(id: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|agent| agent.id == id)
}

impl Agent {
    pub fn installed(&self, home: &Path) -> bool {
        self.signs.iter().any(|sign| home.join(sign).exists())
    }

    /// Where a new skill goes.
    pub fn folder_for_new(&self, home: &Path, project: Option<&Path>) -> Option<PathBuf> {
        match project {
            Some(project) => Some(project.join(self.project_folders.first()?)),
            None => Some(home.join(self.user_folders.first()?)),
        }
    }

    pub fn view(&self, home: &Path) -> AgentView {
        AgentView {
            id: self.id,
            name: self.name,
            installed: self.installed(home),
            user_switch: self.switch != Switch::None,
            project_switch: matches!(
                self.switch,
                Switch::Overrides { .. } | Switch::JsonList { .. }
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentView {
    pub id: &'static str,
    pub name: &'static str,
    pub installed: bool,
    /// Skills can be turned off for all projects.
    pub user_switch: bool,
    /// Skills can be turned off for a single project.
    pub project_switch: bool,
}
