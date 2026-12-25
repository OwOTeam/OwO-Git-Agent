//! Adds the tools of this program to the agents the user starts by hand. The
//! agents change their own settings; this program only asks them to.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::board::Agent;
use serde::Serialize;

use super::Workspace;
use crate::agents::{Pushing, command};
use crate::error::{EngineError, Result};

const NAME: &str = "owo-git-agent";
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Serialize)]
pub struct ToolsView {
    pub agent: Agent,
    /// Whether the agent is on this computer.
    pub installed: bool,
    pub connected: bool,
}

impl Workspace {
    pub async fn connected_tools(&self) -> Vec<ToolsView> {
        let ask = async |agent| {
            let known = self.tell(agent, &["mcp", "get", NAME]).await;
            let missing = |error: &EngineError| error.code == "agent_not_found";
            ToolsView {
                agent,
                installed: !known.as_ref().is_err_and(missing),
                connected: known.is_ok(),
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
        let mut args = vec!["mcp", "add"];
        if agent == Agent::Claude {
            args.extend(["--scope", "user"]);
        }
        args.extend([NAME, "--", &program, "mcp"]);
        self.tell(agent, &args).await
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
        // Not in a project, which could have settings of its own.
        let folder = &self.home.data;
        std::fs::create_dir_all(folder)?;
        let mut command = command(self.program_of(agent), folder, &Pushing::Allowed);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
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
            return Ok(());
        }
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(EngineError::new("agent_failed", said))
    }
}
