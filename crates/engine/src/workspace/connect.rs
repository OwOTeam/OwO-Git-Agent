//! Adds the tools of this program to the agents the user starts by hand. The
//! agents change their own settings; this program only asks them to.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::requests::{WANTED_LIMIT, patience};
use owo_git_domain::visits::Visitor;
use serde::Serialize;
use serde_json::{Value, json};
use toml_edit::value;

use super::Workspace;
use crate::agents::{Pushing, command};
use crate::error::{EngineError, Result};
use crate::skills::{patched_toml, replace, replace_if, unreadable};
use crate::talks::{claude_settings, folder_of};

const NAME: &str = "owo-git-agent";
const TIMEOUT: Duration = Duration::from_secs(30);
/// In the settings of Codex.
const LIMIT: &str = "tool_timeout_sec";
/// Seconds. Claude Code gives up after half an hour in which it hears nothing
/// (documentation of 2026-12-25), but the user can have made that shorter for
/// all servers. In the entry of this program it says the same once more, and
/// that counts. It is about the whole call, so there is time left for Git after
/// the user has agreed.
const CLAUDE_LIMIT: u64 = 30 * 60;

#[derive(Debug, Clone, Serialize)]
pub struct ToolsView {
    pub agent: Agent,
    /// Whether the agent is on this computer.
    pub installed: bool,
    pub connected: bool,
    /// Seconds the user has to answer a request of this agent.
    pub waits: Option<u64>,
    /// Its settings let it give up on a tool too early, or do not say when. That
    /// can be changed.
    pub is_hasty: bool,
}

impl Workspace {
    pub async fn connected_tools(&self) -> Vec<ToolsView> {
        let ask = async |agent| {
            let known = self.tell(agent, &["mcp", "get", NAME]).await;
            let missing = |error: &EngineError| error.code == "agent_not_found";
            let limit = match known.is_ok() {
                true => Some(self.limit_of(agent).await),
                false => None,
            };
            ToolsView {
                agent,
                installed: !known.as_ref().is_err_and(missing),
                connected: known.is_ok(),
                waits: limit.map(|limit| match agent {
                    // As far as anybody knows.
                    Agent::Claude => patience(Some(limit.unwrap_or(CLAUDE_LIMIT))),
                    Agent::Codex => patience(limit),
                }),
                is_hasty: limit.is_some_and(|limit| limit.is_none_or(|limit| limit < WANTED_LIMIT)),
            }
        };
        let (codex, claude) = tokio::join!(ask(Agent::Codex), ask(Agent::Claude));
        vec![codex, claude]
    }

    /// `program` is this program itself. It carries the messages.
    pub async fn connect_tools(&self, agent: Agent, program: &Path) -> Result<()> {
        // It may have been moved since, and then the old entry leads nowhere.
        let _ = self.disconnect_tools(agent).await;
        let program = program.to_string_lossy();
        if agent == Agent::Claude {
            let entry = json!({ "type": "stdio", "command": program, "args": ["mcp"] });
            match self.add_to_claude(&with_claude_limit(entry)).await {
                Ok(()) => return Ok(()),
                // It works without, only with a limit nobody knows.
                Err(error) => tracing::warn!(code = error.code, "the limit was not taken"),
            }
        }
        let mut args = vec!["mcp", "add"];
        if agent == Agent::Claude {
            args.extend(["--scope", "user"]);
        }
        args.extend([NAME, "--", &program, "mcp"]);
        self.tell(agent, &args).await?;
        if agent == Agent::Codex
            && let Err(error) = self.wait_longer(agent).await
        {
            // It works, only with less time for the user to answer.
            tracing::warn!(code = error.code, "the limit of an agent stays as it was");
        }
        Ok(())
    }

    /// How long an agent that calls itself this way waits for the user.
    pub(super) async fn patience_with(&self, visitor: &Visitor) -> u64 {
        patience(match visitor.name.as_deref() {
            Some("Claude Code") => {
                let limit = self.limit_of(Agent::Claude).await;
                Some(limit.unwrap_or(CLAUDE_LIMIT))
            }
            Some("Codex") => self.limit_of(Agent::Codex).await,
            _ => None,
        })
    }

    /// Seconds after which an agent gives up on a tool of this program, if the
    /// entry of this program says so.
    async fn limit_of(&self, agent: Agent) -> Option<u64> {
        if agent == Agent::Claude {
            // It ignores what is shorter than a second.
            let limit = self.entry_in_claude()?["timeout"].as_u64()?;
            return (limit >= 1000).then_some(limit / 1000);
        }
        let said = self.hear(agent, &["mcp", "get", NAME, "--json"]).await;
        let entry: Value = serde_json::from_str(&said.ok()?).ok()?;
        entry[LIMIT].as_f64().map(|seconds| seconds as u64)
    }

    /// Lets an agent wait until the user has answered. Nothing else in the entry
    /// of this program changes.
    pub async fn wait_longer(&self, agent: Agent) -> Result<()> {
        let _alone = self.skill_lock.lock().await;
        match agent {
            Agent::Claude => self.claude_waits_longer().await,
            Agent::Codex => self.codex_waits_longer().await,
        }
    }

    /// Its own commands can take an entry out and put it in, but not change it.
    async fn claude_waits_longer(&self) -> Result<()> {
        let missing = || EngineError::new("skill_settings_unreadable", ".claude.json");
        let before = self.entry_in_claude().ok_or_else(missing)?;
        self.disconnect_tools(Agent::Claude).await?;
        let added = self.add_to_claude(&with_claude_limit(before.clone())).await;
        if added.is_ok() && self.limit_of(Agent::Claude).await == Some(CLAUDE_LIMIT) {
            return Ok(());
        }
        // Back to what it was. Without an entry, the agent would have no tools.
        let _ = self.disconnect_tools(Agent::Claude).await;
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

    /// Codex gives up on a tool after a minute, and `codex mcp add` cannot say
    /// otherwise. So this is the one line of its settings that is written here.
    async fn codex_waits_longer(&self) -> Result<()> {
        let folder = folder_of(&self.home, Agent::Codex);
        let file = folder.ok_or_else(|| EngineError::new("bad_request", "agent"))?;
        let file = file.join("config.toml");
        let before = std::fs::read_to_string(&file).map_err(|_| unreadable(&file))?;
        let after = with_limit(&before).ok_or_else(|| unreadable(&file))?;
        if !replace_if(&file, &before, &after)? {
            let file = file.display().to_string();
            return Err(EngineError::new("file_changed", file));
        }
        if self.limit_of(Agent::Codex).await == Some(WANTED_LIMIT) {
            return Ok(());
        }
        // With a value it does not understand, Codex would not start at all.
        replace(&file, &before)?;
        Err(EngineError::new("agent_failed", LIMIT))
    }

    pub async fn disconnect_tools(&self, agent: Agent) -> Result<()> {
        let mut args = vec!["mcp", "remove"];
        if agent == Agent::Claude {
            args.extend(["--scope", "user"]);
        }
        args.push(NAME);
        self.tell(agent, &args).await
    }

    async fn tell(&self, agent: Agent, args: &[&str]) -> Result<()> {
        self.hear(agent, args).await.map(|_| ())
    }

    /// What the program of the agent prints.
    pub(super) async fn hear(&self, agent: Agent, args: &[&str]) -> Result<String> {
        // Not in a project, which could have settings of its own.
        let folder = &self.home.data;
        std::fs::create_dir_all(folder)?;
        let mut command = command(self.program_of(agent), folder, &Pushing::Allowed);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let output = tokio::time::timeout(TIMEOUT, command.output()).await;
        let output = output
            .map_err(|_| EngineError::new("agent_failed", "no answer"))?
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => EngineError::code("agent_not_found"),
                _ => EngineError::new("agent_failed", error.to_string()),
            })?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(EngineError::new("agent_failed", said))
    }
}

fn with_claude_limit(mut entry: Value) -> Value {
    // Milliseconds here, and seconds for Codex.
    entry["timeout"] = json!(CLAUDE_LIMIT * 1000);
    entry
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
