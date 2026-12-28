//! A single question on a disposable copy. No task token, tool server,
//! detached turn or stderr from the agent crosses this boundary.

use std::path::Path;

use owo_git_domain::board::Agent;
use owo_git_domain::plan::{Credits, Window};
use owo_git_domain::usage::Paid;
use serde_json::Value;

use super::{Account, Pushing, Talking, Used, claude, codex, command};
use crate::error::{EngineError, Result};
use crate::store::Home;
use crate::talks::folder_of;
use crate::tree::Signal;

/// The MCP bridge and our hooks must decline work from the copy, too.
pub const ASK_COPY: &str = "OWO_GIT_AGENT_ASK_COPY";

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TurnState {
    #[default]
    Reserved,
    Sent,
    Accepted,
}

pub(super) type Limits<'a> = dyn Fn(&[Window], Option<&Option<Credits>>) + Sync + 'a;

pub(crate) struct CopyTurn<'a> {
    pub agent: Agent,
    pub program: &'a Path,
    pub folder: &'a Path,
    pub record: &'a Path,
    pub id: &'a str,
    pub prompt: &'a str,
    pub pushing: &'a Pushing,
    /// Run under the same revocable access as the original request, once
    /// the copy has reported its own account and limits, before sending text.
    pub verify: &'a (dyn Fn(Account) -> Result<Option<Paid>> + Sync),
    pub update: &'a Limits<'a>,
}

// The caller may drop the future at any await, including initialization.
// Stop the whole group immediately, even when a tool request never returns.
struct Running(Option<Talking>);

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(process) = self.0.take() {
            process.end_with(Signal::Kill);
        }
    }
}

pub(super) fn failed() -> EngineError {
    EngineError::code("ask_failed")
}

pub(super) fn tool() -> EngineError {
    EngineError::code("ask_used_tool")
}

pub(crate) async fn ask_copy(
    copy: CopyTurn<'_>,
    used: &mut Vec<Used>,
    started: &mut TurnState,
) -> Result<String> {
    if std::env::var_os(ASK_COPY).is_some() {
        return Err(EngineError::code("ask_nested"));
    }
    if !copy.folder.is_dir() {
        return Err(EngineError::code("ask_folder"));
    }
    if !matches!(copy.pushing, Pushing::Refused { .. })
        || copy.id.starts_with('-')
        || !copy.record.is_file()
    {
        return Err(failed());
    }
    let mut command = command(copy.program, copy.folder, copy.pushing);
    #[cfg(unix)]
    command.process_group(0);
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("OWO_GIT_AGENT_")
        {
            command.env_remove(key);
        }
    }
    command.env(ASK_COPY, "1");
    match copy.agent {
        Agent::Claude => claude::configure(&mut command, copy.id),
        Agent::Codex => codex::configure(&mut command),
    }
    let mut running = Running(Some(Talking::start(command).map_err(|_| failed())?));
    let process = running.0.as_mut().ok_or_else(failed)?;
    let result = match copy.agent {
        Agent::Claude => claude::answer(&copy, process, used, started).await,
        Agent::Codex => codex::answer(&copy, process, used, started).await,
    };
    if result.as_ref().is_err_and(|e| e.code == "ask_failed")
        && *started == TurnState::Reserved
        && process.unknown_option().await
    {
        return Err(EngineError::code("ask_version"));
    }
    result
}

/// A subscription in the account screen does not rule out a key in the
/// project. Look for an override before the question about payment appears.
pub(crate) fn may_charge(home: &Home, agent: Agent, folder: &Path) -> bool {
    let Some(own) = folder_of(home, agent) else {
        return true;
    };
    let names = match agent {
        Agent::Claude => CLAUDE,
        Agent::Codex => &["OPENAI_API_KEY", "OPENAI_BASE_URL", "CODEX_API_KEY"],
    };
    if !home.isolated && names.iter().any(|key| std::env::var_os(key).is_some()) {
        return true;
    }
    if charged_in(agent, &own) {
        return true;
    }
    // A user can also share the folder immediately above a repository.
    // If it is outside Git, its ancestors are not project config layers.
    let root = folder
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(folder);
    for parent in folder.ancestors() {
        let local = match agent {
            Agent::Claude => ".claude",
            Agent::Codex => ".codex",
        };
        if charged_in(agent, &parent.join(local)) {
            return true;
        }
        if parent == root {
            break;
        }
    }
    false
}

const CLAUDE: &[&str] = &[
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
];

fn charged_in(agent: Agent, folder: &Path) -> bool {
    let files: &[&str] = match agent {
        Agent::Claude => &["settings.json", "settings.local.json"],
        Agent::Codex => &["config.toml"],
    };
    files.iter().any(|name| {
        let file = folder.join(name);
        match file.symlink_metadata() {
            Err(error) => return error.kind() != std::io::ErrorKind::NotFound,
            Ok(meta) if !meta.is_file() || meta.len() > 2 * 1024 * 1024 => return true,
            _ => {}
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            return true;
        };
        match agent {
            Agent::Claude => {
                let Ok(settings) = serde_json::from_str::<Value>(&text) else {
                    return true;
                };
                settings.get("apiKeyHelper").is_some()
                    || CLAUDE.iter().any(|key| settings["env"].get(*key).is_some())
            }
            Agent::Codex => {
                let Ok(settings) = text.parse::<toml_edit::DocumentMut>() else {
                    return true;
                };
                settings.get("openai_base_url").is_some()
                    || settings.get("chatgpt_base_url").is_some()
                    || settings
                        .get("model_provider")
                        .is_some_and(|item| item.as_str() != Some("openai"))
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_project_and_the_agents_own_settings() {
        let place = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(place.path());
        let project = place.path().join("repo");
        let claude = project.join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::create_dir(project.join(".git")).unwrap();
        let charges = |agent| may_charge(&home, agent, &project.join("sub"));
        assert!(!charges(Agent::Claude));
        std::fs::write(
            claude.join("settings.local.json"),
            r#"{"apiKeyHelper":"other"}"#,
        )
        .unwrap();
        assert!(charges(Agent::Claude));
        let codex = home.data.join("agents/codex");
        std::fs::create_dir_all(&codex).unwrap();
        assert!(!charges(Agent::Codex));
        std::fs::write(codex.join("config.toml"), "model_provider = 'elsewhere'").unwrap();
        assert!(charges(Agent::Codex));
    }
}
