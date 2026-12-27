//! Adds the tools of this program to the agents the user starts by hand.
//! Claude Code and Codex change their own settings; Antigravity has no timeout
//! option on its command line, so only its one entry is edited here.

mod antigravity;
mod claude;
mod codex;

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::requests::{WANTED_LIMIT, patience};
use owo_git_domain::visits::Visitor;
use serde::{Deserialize, Serialize};

use self::claude::CLAUDE_LIMIT;
use super::Workspace;
use crate::agents::{Pushing, command};
use crate::error::{EngineError, Result};

const NAME: &str = "owo-git-agent";
const TIMEOUT: Duration = Duration::from_secs(30);

/// Programs whose settings can be connected to the MCP server of this program.
/// Kept apart from `domain::board::Agent`, which is stored in files read by
/// older versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolAgent {
    Claude,
    Codex,
    Antigravity,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolsView {
    pub agent: ToolAgent,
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
        let (codex, claude, antigravity) = tokio::join!(
            self.cli_tools_view(Agent::Codex),
            self.cli_tools_view(Agent::Claude),
            self.antigravity_tools_view(),
        );
        vec![codex, claude, antigravity]
    }

    async fn cli_tools_view(&self, agent: Agent) -> ToolsView {
        let known = self.tell(agent, &["mcp", "get", NAME]).await;
        let missing = |error: &EngineError| error.code == "agent_not_found";
        let limit = match known.is_ok() {
            true => Some(self.cli_limit_of(agent).await),
            false => None,
        };
        let tool_agent = match agent {
            Agent::Claude => ToolAgent::Claude,
            Agent::Codex => ToolAgent::Codex,
        };
        ToolsView {
            agent: tool_agent,
            installed: !known.as_ref().is_err_and(missing),
            connected: known.is_ok(),
            waits: limit.map(|limit| match agent {
                // As far as anybody knows.
                Agent::Claude => patience(Some(limit.unwrap_or(CLAUDE_LIMIT))),
                Agent::Codex => patience(limit),
            }),
            is_hasty: limit.is_some_and(|limit| limit.is_none_or(|limit| limit < WANTED_LIMIT)),
        }
    }

    /// `program` is this program itself. It carries the messages.
    pub async fn connect_tools(&self, agent: ToolAgent, program: &Path) -> Result<()> {
        match agent {
            ToolAgent::Claude => self.connect_claude(program).await,
            ToolAgent::Codex => self.connect_codex(program).await,
            ToolAgent::Antigravity => self.connect_antigravity(program).await,
        }
    }

    /// How long an agent that calls itself this way waits for the user.
    pub(super) async fn patience_with(&self, visitor: &Visitor) -> u64 {
        patience(match visitor.name.as_deref() {
            Some("Claude Code") => {
                let limit = self.cli_limit_of(Agent::Claude).await;
                Some(limit.unwrap_or(CLAUDE_LIMIT))
            }
            Some("Codex") => self.cli_limit_of(Agent::Codex).await,
            Some("Antigravity") => Some(self.antigravity_limit().await),
            _ => None,
        })
    }

    async fn cli_limit_of(&self, agent: Agent) -> Option<u64> {
        match agent {
            Agent::Claude => self.claude_limit(),
            Agent::Codex => self.codex_limit().await,
        }
    }

    /// Lets an agent wait until the user has answered. Nothing else in the entry
    /// of this program changes.
    pub async fn wait_longer(&self, agent: ToolAgent) -> Result<()> {
        let _alone = self.skill_lock.lock().await;
        match agent {
            ToolAgent::Claude => self.claude_waits_longer().await,
            ToolAgent::Codex => self.codex_waits_longer().await,
            ToolAgent::Antigravity => self.antigravity_waits_longer().await,
        }
    }

    pub async fn disconnect_tools(&self, agent: ToolAgent) -> Result<()> {
        let cli = match agent {
            ToolAgent::Claude => Agent::Claude,
            ToolAgent::Codex => Agent::Codex,
            ToolAgent::Antigravity => return self.disconnect_antigravity().await,
        };
        let mut args = vec!["mcp", "remove"];
        if cli == Agent::Claude {
            args.extend(["--scope", "user"]);
        }
        args.push(NAME);
        self.tell(cli, &args).await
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
