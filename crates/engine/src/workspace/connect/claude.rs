//! Connecting this program's MCP server to Claude Code.

use std::path::Path;

use owo_git_domain::board::Agent;
use serde_json::{Value, json};

use super::{NAME, ToolAgent};
use crate::error::{EngineError, Result};
use crate::talks::claude_settings;
use crate::workspace::Workspace;

/// Seconds. Claude Code gives up after half an hour in which it hears nothing
/// (documentation of 2026-12-25), but the user can have made that shorter for
/// all servers. In the entry of this program it says the same once more, and
/// that counts. It is about the whole call, so there is time left for Git after
/// the user has agreed.
pub(super) const CLAUDE_LIMIT: u64 = 30 * 60;

impl Workspace {
    pub(super) async fn connect_claude(&self, program: &Path) -> Result<()> {
        // It may have been moved since, and then the old entry leads nowhere.
        let _ = self.disconnect_tools(ToolAgent::Claude).await;
        let program = program.to_string_lossy();
        let entry = json!({ "type": "stdio", "command": program, "args": ["mcp"] });
        match self.add_to_claude(&with_claude_limit(entry)).await {
            Ok(()) => return Ok(()),
            // It works without, only with a limit nobody knows.
            Err(error) => tracing::warn!(code = error.code, "the limit was not taken"),
        }
        let args = ["mcp", "add", "--scope", "user", NAME, "--", &program, "mcp"];
        self.tell(Agent::Claude, &args).await
    }

    pub(super) fn claude_limit(&self) -> Option<u64> {
        // It ignores what is shorter than a second.
        let limit = self.entry_in_claude()?["timeout"].as_u64()?;
        (limit >= 1000).then_some(limit / 1000)
    }

    /// Its own commands can take an entry out and put it in, but not change it.
    pub(super) async fn claude_waits_longer(&self) -> Result<()> {
        let missing = || EngineError::new("skill_settings_unreadable", ".claude.json");
        let before = self.entry_in_claude().ok_or_else(missing)?;
        self.disconnect_tools(ToolAgent::Claude).await?;
        let added = self.add_to_claude(&with_claude_limit(before.clone())).await;
        if added.is_ok() && self.claude_limit() == Some(CLAUDE_LIMIT) {
            return Ok(());
        }
        // Back to what it was. Without an entry, the agent would have no tools.
        let _ = self.disconnect_tools(ToolAgent::Claude).await;
        self.add_to_claude(&before).await?;
        added.and(Err(EngineError::new("agent_failed", "timeout")))
    }

    async fn add_to_claude(&self, entry: &Value) -> Result<()> {
        let entry = entry.to_string();
        let args = ["mcp", "add-json", "--scope", "user", NAME, &entry];
        self.tell(Agent::Claude, &args).await
    }

    /// The entry of this program. Nothing else is taken from the file, and it is
    /// only read: Claude Code writes it.
    fn entry_in_claude(&self) -> Option<Value> {
        let text = std::fs::read(claude_settings(&self.home)?).ok()?;
        let mut settings: Value = serde_json::from_slice(&text).ok()?;
        let entry = settings.get_mut("mcpServers")?.get_mut(NAME)?.take();
        entry.is_object().then_some(entry)
    }
}

fn with_claude_limit(mut entry: Value) -> Value {
    // Milliseconds here, and seconds for Codex.
    entry["timeout"] = json!(CLAUDE_LIMIT * 1000);
    entry
}
