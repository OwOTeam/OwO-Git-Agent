//! One conversation from the board: reading it again, and going on with it in
//! the program it was held in.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::board::transcript::Said;
use owo_git_domain::board::{Above, Agent, Talk};
use serde::Serialize;
use tokio::process::Command;

use super::Workspace;
use crate::error::{EngineError, Result};

/// The app may have to start first.
const OPEN_TIMEOUT: Duration = Duration::from_secs(30);

/// Part of a conversation, for reading only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TalkPage {
    pub title: String,
    pub updated_at: String,
    pub messages: Vec<Said>,
    /// Place of the first message in the conversation, counted from zero. Pass
    /// it as `before` to read what was said earlier.
    pub first: usize,
    pub total: usize,
}

impl Workspace {
    /// Messages up to `before`, or the latest ones.
    pub async fn read_talk(
        &self,
        id: &str,
        agent: Agent,
        talk: &str,
        before: Option<usize>,
        limit: usize,
    ) -> Result<TalkPage> {
        let known = self.find_talk(id, agent, talk).await?;
        let mut messages = self.boards.library.transcript(agent, talk).await?;
        let total = messages.len();
        let end = before.unwrap_or(total).min(total);
        let first = end.saturating_sub(limit);
        messages.truncate(end);
        messages.drain(..first);
        Ok(TalkPage {
            title: known.title,
            updated_at: known.updated_at,
            messages,
            first,
            total,
        })
    }

    /// Only conversations about this project can be read, never any file.
    async fn find_talk(&self, id: &str, agent: Agent, talk: &str) -> Result<Talk> {
        // Including the folder above, whether or not the board uses it.
        let mut above = Above {
            wanted: Some(true),
            ..Above::default()
        };
        let talks = self.talks(id, &mut above).await?;
        talks
            .into_iter()
            .find(|known| known.agent == agent && known.id == talk)
            .ok_or_else(|| EngineError::new("unknown_talk", talk))
    }

    /// Opens a conversation of Claude Code in the Claude app.
    pub async fn open_talk(&self, id: &str, agent: Agent, talk: &str) -> Result<()> {
        if agent != Agent::Claude {
            return Err(EngineError::new("bad_request", "only Claude has an app"));
        }
        self.find_talk(id, agent, talk).await?;
        // Claude looks for conversations by the folder it is started in. A
        // work tree may be gone, and then the project is the best guess.
        let held = self.boards.library.folder(agent, talk)?;
        let project = PathBuf::from(self.repo(id)?.path);
        let folder = if held.is_dir() { held } else { project };
        let mut command = Command::new(&self.claude);
        command
            .current_dir(folder)
            .args(["--desktop", "--resume", talk])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let output = tokio::time::timeout(OPEN_TIMEOUT, command.output()).await;
        let output = output
            .map_err(|_| EngineError::new("claude_failed", "no answer"))?
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => EngineError::code("claude_not_found"),
                _ => EngineError::new("claude_failed", error.to_string()),
            })?;
        tracing::info!(exit = output.status.code(), "claude");
        if output.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(EngineError::new("claude_failed", said))
    }
}

/// The command line tool. A service started from the menu of the system may
/// not have the user's own folder in its `PATH`.
pub(super) fn locate_claude() -> PathBuf {
    if let Some(program) = std::env::var_os("OWO_GIT_AGENT_CLAUDE") {
        return PathBuf::from(program);
    }
    let name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let own = directories::BaseDirs::new().map(|folders| folders.home_dir().join(".local/bin"));
    std::env::split_paths(&paths)
        .chain(own)
        .map(|folder| folder.join(name))
        .find(|program| program.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}
