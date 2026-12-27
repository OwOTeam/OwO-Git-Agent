//! Connecting this program's MCP server to Codex.

use std::path::Path;

use owo_git_domain::board::Agent;
use owo_git_domain::requests::WANTED_LIMIT;
use serde_json::Value;
use toml_edit::value;

use super::{NAME, ToolAgent};
use crate::error::{EngineError, Result};
use crate::skills::{patched_toml, replace, replace_if, unreadable};
use crate::talks::folder_of;
use crate::workspace::Workspace;

/// In the settings of Codex.
const LIMIT: &str = "tool_timeout_sec";

impl Workspace {
    pub(super) async fn connect_codex(&self, program: &Path) -> Result<()> {
        // It may have been moved since, and then the old entry leads nowhere.
        let _ = self.disconnect_tools(ToolAgent::Codex).await;
        let program = program.to_string_lossy();
        let args = ["mcp", "add", NAME, "--", &program, "mcp"];
        self.tell(Agent::Codex, &args).await?;
        if let Err(error) = self.wait_longer(ToolAgent::Codex).await {
            // It works, only with less time for the user to answer.
            tracing::warn!(code = error.code, "the limit of an agent stays as it was");
        }
        Ok(())
    }

    pub(super) async fn codex_limit(&self) -> Option<u64> {
        let said = self
            .hear(Agent::Codex, &["mcp", "get", NAME, "--json"])
            .await;
        let entry: Value = serde_json::from_str(&said.ok()?).ok()?;
        entry[LIMIT].as_f64().map(|seconds| seconds as u64)
    }

    /// Codex gives up on a tool after a minute, and `codex mcp add` cannot say
    /// otherwise. So this is the one line of its settings that is written here.
    pub(super) async fn codex_waits_longer(&self) -> Result<()> {
        let folder = folder_of(&self.home, Agent::Codex);
        let file = folder.ok_or_else(|| EngineError::new("bad_request", "agent"))?;
        let file = file.join("config.toml");
        let before = std::fs::read_to_string(&file).map_err(|_| unreadable(&file))?;
        let after = with_limit(&before).ok_or_else(|| unreadable(&file))?;
        if !replace_if(&file, &before, &after)? {
            let file = file.display().to_string();
            return Err(EngineError::new("file_changed", file));
        }
        if self.codex_limit().await == Some(WANTED_LIMIT) {
            return Ok(());
        }
        // With a value it does not understand, Codex would not start at all.
        replace(&file, &before)?;
        Err(EngineError::new("agent_failed", LIMIT))
    }
}

/// Only the one line in the entry of this program is different. `None` if there
/// is no such entry, or if the file cannot be read.
fn with_limit(text: &str) -> Option<String> {
    patched_toml(text, |content| {
        let entry = content.get_mut("mcp_servers")?.get_mut(NAME)?;
        let entry = entry.as_table_like_mut()?;
        entry.insert(LIMIT, value(i64::try_from(WANTED_LIMIT).ok()?));
        Some(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_one_line_of_the_settings() {
        let text = "# Mine\nmodel = \"x\" # why\n\n[mcp_servers.other]\ncommand = \"a\"\n\n\
                    [mcp_servers.owo-git-agent]\ncommand = \"b\"\nargs = [\"mcp\"]\n\n[tui]\nx = 1\n";
        let changed = with_limit(text).unwrap();
        let expected = text.replace("[\"mcp\"]\n", "[\"mcp\"]\ntool_timeout_sec = 600\n");
        assert_eq!(changed, expected);
        // Once more, or over another value, there is still one line.
        assert_eq!(with_limit(&changed).unwrap(), expected);
        let other = expected.replace("= 600", "= 30.5");
        assert_eq!(with_limit(&other).unwrap(), expected);
        // As Windows writes it, and without an end of the last line.
        let windows = text.trim_end().replace('\n', "\r\n");
        let expected = expected.trim_end().replace('\n', "\r\n");
        assert_eq!(with_limit(&windows).unwrap(), expected);
        assert_eq!(with_limit(&expected).unwrap(), expected);
        // In one line, as some people write it.
        let short = "mcp_servers.owo-git-agent = { command = \"b\" }\n";
        assert!(
            with_limit(short)
                .unwrap()
                .contains("tool_timeout_sec = 600")
        );
    }

    #[test]
    fn leaves_what_it_does_not_understand() {
        for text in ["", "a = ", "[mcp_servers.other]\n", "mcp_servers = 3\n"] {
            assert_eq!(with_limit(text), None, "{text}");
        }
    }
}
