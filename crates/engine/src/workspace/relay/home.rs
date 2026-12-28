//! Startup files for one turn. This module never starts an agent.

use owo_git_domain::board::Agent;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::task::{Permission, route::executor};
use serde_json::json;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use super::{Ticket, Workspace};
use crate::{EngineError, Result, store::write_private};

const CORE: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_ALL",
    "TERM",
    "TMPDIR",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "SYSTEMROOT",
    "WINDIR",
    "COMSPEC",
    "PATHEXT",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "PROGRAMDATA",
    "HOMEDRIVE",
    "HOMEPATH",
    "USERNAME",
];
const GUARD: &[&str] = &[
    "OWO_GIT_AGENT_TASK_URL",
    crate::hold::TASK_TURN,
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_KEY_*",
    "GIT_CONFIG_VALUE_*",
];

pub struct CodexHome {
    directory: PathBuf,
    _temporary: Option<tempfile::TempDir>,
    pub(crate) stopped: CancellationToken,
    pub(crate) agent: Agent,
    pub(crate) model: String,
    url: String,
    word: String,
}

impl CodexHome {
    pub fn path(&self) -> &Path {
        &self.directory
    }

    pub(crate) fn contains_word(&self, line: &str) -> bool {
        line.contains(&self.word)
    }

    /// Apply after agents::command and guard. Keep only the explicit Git
    /// settings of this command. No inherited API keys, login or OTLP settings.
    pub fn apply(&self, command: &mut Command) {
        let core = std::env::vars_os().filter(|(k, _)| core_name(k));
        let mut explicit = Vec::new();
        let mut settings = std::collections::BTreeMap::new();
        for (name, value) in command.as_std().get_envs() {
            let (Some(key), Some(value)) = (name.to_str(), value) else {
                continue;
            };
            if GUARD.contains(&key) || key.eq_ignore_ascii_case("PATH") {
                explicit.push((name.to_owned(), value.to_owned()));
            }
            for prefix in ["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"] {
                if let Some(index) = key
                    .strip_prefix(prefix)
                    .and_then(|n| n.parse::<usize>().ok())
                {
                    settings
                        .entry(index)
                        .or_insert_with(Vec::new)
                        .push((prefix, value.to_owned()));
                }
            }
        }
        // agents::command appends its entries after the parent's. We dropped
        // the parent's values, so close the gap or Git refuses all commands.
        command.env_clear().envs(core).envs(explicit);
        command.env("GIT_CONFIG_COUNT", settings.len().to_string());
        for (index, pair) in settings.into_values().enumerate() {
            for (prefix, value) in pair {
                command.env(format!("{prefix}{index}"), value);
            }
        }
        command.env("NO_PROXY", "127.0.0.1,localhost,::1");
        match self.agent {
            Agent::Codex => {
                command
                    .env("CODEX_HOME", self.path())
                    .env("OWO_TASK_WORD", &self.word);
            }
            Agent::Claude => {
                command
                    .env("CLAUDE_CONFIG_DIR", self.path())
                    .env("ANTHROPIC_BASE_URL", &self.url)
                    .env("ANTHROPIC_AUTH_TOKEN", &self.word)
                    .env("ANTHROPIC_DEFAULT_HAIKU_MODEL", &self.model)
                    .env("CLAUDE_CODE_SUBPROCESS_ENV_SCRUB", "1")
                    .env("CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST", "1")
                    .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
                    .env("CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL", "1")
                    .env("CLAUDE_CODE_DISABLE_LEGACY_MODEL_REMAP", "1")
                    .env("CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK", "1")
                    .env("DISABLE_TELEMETRY", "1");
            }
        }
    }
}

pub(in crate::workspace) fn core_name(key: &OsStr) -> bool {
    key.to_str()
        .is_some_and(|key| CORE.iter().any(|name| key.eq_ignore_ascii_case(name)))
}

impl Workspace {
    /// Keep the returned directory alive until the process has exited.
    pub fn codex_home(
        &self,
        ticket: &Ticket,
        port: u16,
        permission: Permission,
    ) -> Result<CodexHome> {
        let root = self.home.data.join("relay");
        std::fs::create_dir_all(&root)?;
        let directory = tempfile::Builder::new().prefix("turn-").tempdir_in(root)?;
        let mut home = self.prepare_home(ticket, port, permission, directory.path())?;
        home._temporary = Some(directory);
        Ok(home)
    }

    /// The conversation belongs to a single destination. Only the settings
    /// are replaced on resume: the ticket and listening port may have changed.
    pub(crate) fn task_home(
        &self,
        ticket: &Ticket,
        port: u16,
        permission: Permission,
        session: &str,
    ) -> Result<CodexHome> {
        if session.is_empty() || !session.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(EngineError::code("bad_file"));
        }
        let root = self.home.data.join("relay");
        std::fs::create_dir_all(&root)?;
        let directory = root.join(session);
        let builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            let mut private = builder;
            std::os::unix::fs::DirBuilderExt::mode(&mut private, 0o700);
            private
        };
        if let Err(error) = builder.create(&directory)
            && (error.kind() != std::io::ErrorKind::AlreadyExists
                || !directory.symlink_metadata()?.is_dir())
        {
            return Err(error.into());
        }
        self.prepare_home(ticket, port, permission, &directory)
    }

    fn prepare_home(
        &self,
        ticket: &Ticket,
        port: u16,
        permission: Permission,
        directory: &Path,
    ) -> Result<CodexHome> {
        let turn = self.admitted(ticket.id(), ticket.word())?;
        if permission == Permission::Full && turn.policy == AiPolicy::LocalOnly {
            return Err(EngineError::code("ai_local_only"));
        }
        let url = format!("http://127.0.0.1:{port}/relay/{}", ticket.id());
        let model = &turn.destination.model;
        let agent = executor(turn.destination.provider);
        if agent == Agent::Codex {
            let catalog = directory.join("models.json");
            let window = ticket.context.tokens;
            let config = settings(
                &catalog,
                &format!("{url}/v1"),
                model,
                window,
                permission,
                cfg!(windows),
            )?;
            write_private(&catalog, models(model, window).as_bytes())?;
            write_private(&directory.join("config.toml"), config.as_bytes())?;
        }
        Ok(CodexHome {
            directory: directory.to_owned(),
            _temporary: None,
            agent,
            url,
            model: model.clone(),
            stopped: ticket.cancelled_token(),
            word: ticket.word().to_owned(),
        })
    }
}

fn models(model: &str, window: u64) -> String {
    json!({"models":[{
        "slug":model,"display_name":model,"description":"Task model","priority":1,
        "visibility":"list","supported_in_api":true,"supported_reasoning_levels":[],
        "shell_type":"unified_exec","base_instructions":"Use the available functions to carry out the user's task.",
        "supports_reasoning_summaries":false,"support_verbosity":false,
        "supports_parallel_tool_calls":false,"experimental_supported_tools":[],
        "truncation_policy":{"mode":"tokens","limit":window.min(10000)},
        "context_window":window,"max_context_window":window,"input_modalities":["text"],
        "effective_context_window_percent":95,"default_reasoning_summary":"none"
    }]}).to_string()
}

fn settings(
    catalog: &Path,
    url: &str,
    model: &str,
    window: u64,
    permission: Permission,
    windows: bool,
) -> Result<String> {
    let (sandbox, approval) = match permission {
        Permission::Plan => ("read-only", "never"),
        Permission::Manual => ("read-only", "on-request"),
        Permission::Auto => ("workspace-write", "on-request"),
        Permission::Full => ("danger-full-access", "never"),
    };
    let path = catalog
        .to_str()
        .ok_or_else(|| EngineError::code("no_home_folder"))?;
    let allowed: Vec<_> = CORE.iter().chain(GUARD).collect();
    // JSON string escaping is valid for these TOML basic strings, including
    // drive letters, backslashes, double quotes and non-ASCII folder names.
    let text = format!(
        r#"model = {model}
model_provider = "owo_task"
model_catalog_json = {catalog}
model_context_window = {window}
model_post_turn_compact_threshold_percent = 0
sandbox_mode = "{sandbox}"
approval_policy = "{approval}"
approvals_reviewer = "user"
allow_login_shell = false
check_for_update_on_startup = false
web_search = "disabled"

[analytics]
enabled = false
[feedback]
enabled = false
[otel]
exporter = "none"
trace_exporter = "none"
metrics_exporter = "none"
log_sse_deltas = false
log_user_prompt = false
log_agent_responses = false
[agents]
enabled = false
[features]
apps = false
plugins = false
hooks = false
multi_agent = false
memories = false
goals = false
image_generation = false
browser_use = false
computer_use = false
in_app_browser = false
api_key_model_discovery = false
remote_models = false
remote_compaction_v2 = false
statsig_gates = false

[shell_environment_policy]
inherit = "all"
ignore_default_excludes = true
exclude = ["OWO_TASK_WORD"]
include_only = {allowed}

[model_providers.owo_task]
name = "OwO"
base_url = {url}
wire_api = "responses"
env_key = "OWO_TASK_WORD"
requires_openai_auth = false
supports_websockets = false
request_max_retries = 0
stream_max_retries = 0
[model_providers.owo_task.capabilities]
remote_compaction = "unsupported"
"#,
        model = json!(model),
        catalog = json!(path),
        url = json!(url),
        allowed = json!(allowed)
    );
    text.parse::<toml_edit::DocumentMut>()
        .map_err(|_| EngineError::code("bad_file"))?;
    Ok(if windows {
        text.replace('\n', "\r\n")
    } else {
        text
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    #[test]
    fn windows_paths_newlines_and_human_approvals() {
        let path = std::path::PathBuf::from(r#"C:\My Files\工作\models.json"#);
        for (permission, sandbox, approval) in [
            (Permission::Plan, "read-only", "never"),
            (Permission::Manual, "read-only", "on-request"),
            (Permission::Auto, "workspace-write", "on-request"),
            (Permission::Full, "danger-full-access", "never"),
        ] {
            let text = settings(
                &path,
                "http://127.0.0.1:1/v1",
                "a\"b",
                16384,
                permission,
                true,
            )
            .unwrap();
            assert!(!text.replace("\r\n", "").contains(['\n', '\r']));
            let doc = text.parse::<toml_edit::DocumentMut>().unwrap();
            assert_eq!(doc["model_catalog_json"].as_str(), path.to_str());
            assert_eq!(doc["model"].as_str(), Some("a\"b"));
            assert_eq!(doc["sandbox_mode"].as_str(), Some(sandbox));
            assert_eq!(doc["approval_policy"].as_str(), Some(approval));
            assert_eq!(doc["approvals_reviewer"].as_str(), Some("user"));
            assert_eq!(doc["agents"]["enabled"].as_bool(), Some(false));
            let allow = doc["shell_environment_policy"]["include_only"]
                .as_array()
                .unwrap();
            for key in GUARD {
                assert!(allow.iter().any(|v| v.as_str() == Some(key)));
            }
            assert!(!allow.iter().any(|v| v.as_str() == Some("OWO_TASK_WORD")));
        }
    }
}
