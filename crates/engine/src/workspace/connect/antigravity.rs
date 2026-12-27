//! Antigravity desktop and CLI share `~/.gemini/config/mcp_config.json`.
//! The CLI is never started here: only the entry of this program is edited,
//! and a file that is not understood is left untouched.

use std::path::{Path, PathBuf};

use owo_git_domain::requests::{WANTED_LIMIT, patience};
use serde_json::{Map, Value, json};

use super::{NAME, ToolAgent, ToolsView};
use crate::error::{EngineError, Result};
use crate::skills::{agent_installed, patched, read, rewrite, unreadable};
use crate::workspace::Workspace;
use crate::workspace::skills::waiting;

/// Relative to the user's home folder.
const CONFIG_FILE: &str = ".gemini/config/mcp_config.json";
const SERVERS: &str = "mcpServers";
/// Field name and unit checked against https://antigravity.google/docs/mcp on 2026-12-27.
const LIMIT: &str = "timeoutSeconds";
/// Default per-tool timeout in Antigravity (3 minutes).
const DEFAULT_LIMIT: u64 = 180;
/// 30 minutes, matching Claude Code, so Git still has time after the user agrees.
const ANTIGRAVITY_LIMIT: u64 = 30 * 60;

impl Workspace {
    pub(super) async fn antigravity_tools_view(&self) -> ToolsView {
        let Some(user) = self.skill_places.user.clone() else {
            return empty_view(false);
        };
        waiting(move || {
            let installed = agent_installed("antigravity", &user);
            let Some(entry) = entry_in(&config_path(&user)) else {
                return Ok(empty_view(installed));
            };
            let limit = limit_in(&entry);
            Ok(ToolsView {
                agent: ToolAgent::Antigravity,
                installed,
                connected: true,
                waits: Some(patience(Some(limit.unwrap_or(DEFAULT_LIMIT)))),
                is_hasty: limit.is_none_or(|limit| limit < WANTED_LIMIT),
            })
        })
        .await
        .unwrap_or_else(|_| empty_view(false))
    }

    /// Seconds it waits for one tool, as far as its settings say.
    pub(super) async fn antigravity_limit(&self) -> u64 {
        let Some(user) = self.skill_places.user.clone() else {
            return DEFAULT_LIMIT;
        };
        waiting(move || Ok(entry_in(&config_path(&user)).and_then(|entry| limit_in(&entry))))
            .await
            .ok()
            .flatten()
            .unwrap_or(DEFAULT_LIMIT)
    }

    pub(super) async fn connect_antigravity(&self, program: &Path) -> Result<()> {
        let _alone = self.skill_lock.lock().await;
        let user = self.user_home()?;
        if !agent_installed("antigravity", &user) {
            return Err(EngineError::code("agent_not_found"));
        }
        let file = config_path(&user);
        let program = program.to_string_lossy().into_owned();
        waiting(move || change(&file, |text| with_entry(text, &program))).await
    }

    pub(super) async fn disconnect_antigravity(&self) -> Result<()> {
        let _alone = self.skill_lock.lock().await;
        let user = self.user_home()?;
        let file = config_path(&user);
        waiting(move || change(&file, without_entry)).await
    }

    pub(super) async fn antigravity_waits_longer(&self) -> Result<()> {
        let user = self.user_home()?;
        let file = config_path(&user);
        waiting(move || change(&file, with_timeout)).await
    }

    fn user_home(&self) -> Result<PathBuf> {
        self.skill_places
            .user
            .clone()
            .ok_or_else(|| EngineError::code("no_home_folder"))
    }
}

fn empty_view(installed: bool) -> ToolsView {
    ToolsView {
        agent: ToolAgent::Antigravity,
        installed,
        connected: false,
        waits: None,
        is_hasty: false,
    }
}

fn config_path(user: &Path) -> PathBuf {
    CONFIG_FILE
        .split('/')
        .fold(user.to_path_buf(), |path, part| path.join(part))
}

fn change(file: &Path, edit: impl Fn(&str) -> Option<String>) -> Result<()> {
    rewrite(file, |before| {
        let after = edit(before).ok_or_else(|| unreadable(file))?;
        Ok((after != before).then_some(after))
    })
}

fn entry_in(file: &Path) -> Option<Value> {
    let text = read(file).ok()??;
    let mut settings: Value = serde_json::from_str(&text).ok()?;
    let entry = settings.get_mut(SERVERS)?.get_mut(NAME)?.take();
    entry.is_object().then_some(entry)
}

/// Seconds Antigravity waits for a tool call, if `timeoutSeconds` overrides the
/// default. A negative value turns limits off; `0` or omitted keeps the default.
fn limit_in(entry: &Value) -> Option<u64> {
    let raw = entry.get(LIMIT)?.as_f64()?;
    if !raw.is_finite() || raw == 0.0 {
        return None;
    }
    if raw < 0.0 {
        return Some(u64::MAX);
    }
    Some((raw as u64).max(1))
}

fn json_in(text: &str) -> Option<Map<String, Value>> {
    if text.trim().is_empty() {
        return Some(Map::new());
    }
    serde_json::from_str(text).ok()
}

fn json_with(text: &str, edit: impl Fn(&mut Map<String, Value>) -> Option<()>) -> Option<String> {
    let before = json_in(text)?;
    let mut content = before.clone();
    edit(&mut content)?;
    if content == before {
        return Some(text.to_owned());
    }
    patched(text, &content)
}

fn with_entry(text: &str, program: &str) -> Option<String> {
    json_with(text, |content| {
        let servers = content.entry(SERVERS).or_insert_with(|| json!({}));
        let entry = servers
            .as_object_mut()?
            .entry(NAME)
            .or_insert_with(|| json!({}));
        let entry = entry.as_object_mut()?;
        entry.insert("command".to_owned(), json!(program));
        entry.insert("args".to_owned(), json!(["mcp"]));
        entry.insert(LIMIT.to_owned(), json!(ANTIGRAVITY_LIMIT));
        Some(())
    })
}

fn with_timeout(text: &str) -> Option<String> {
    json_with(text, |content| {
        let entry = content
            .get_mut(SERVERS)?
            .as_object_mut()?
            .get_mut(NAME)?
            .as_object_mut()?;
        entry.insert(LIMIT.to_owned(), json!(ANTIGRAVITY_LIMIT));
        Some(())
    })
}

fn without_entry(text: &str) -> Option<String> {
    let before = json_in(text)?;
    let Some(servers) = before.get(SERVERS) else {
        return Some(text.to_owned());
    };
    let Some(known) = servers.as_object()?.get(NAME) else {
        return Some(text.to_owned());
    };
    if !known.is_object() {
        return None;
    }
    let take = |text: &str, tidies: bool| {
        json_with(text, |content| {
            let Some(servers) = content.get_mut(SERVERS) else {
                return Some(());
            };
            let servers = servers.as_object_mut()?;
            servers.shift_remove(NAME);
            if servers.is_empty() && tidies {
                content.shift_remove(SERVERS);
            }
            Some(())
        })
    };
    let put = |text: &str| {
        json_with(text, |content| {
            let servers = content.entry(SERVERS).or_insert_with(|| json!({}));
            servers
                .as_object_mut()?
                .insert(NAME.to_owned(), known.clone());
            Some(())
        })
    };
    let tidy = take(text, true).filter(|after| put(after).as_deref() == Some(text));
    tidy.or_else(|| take(text, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_and_disconnect_keep_everything_else_byte_for_byte() {
        let texts = [
            "{\n  \"theme\": \"dark\",\n\n  \"n\": 1.50,\n  \"mcpServers\": {\n    \"other\": { \"command\": \"node\", \"args\": [\"a.js\"] }\n  }\n}\n",
            "{\r\n  \"z\": 1,\r\n  \"a\": 2\r\n}",
            "{\"other\":true}",
            "{\n  \"mcpServers\": {},\n  \"a\": 1\n}\n",
            "{\"mcpServers\": {}}",
            "{\r\n  \"mcpServers\": {\"other\": {\"command\": \"x\"}}\r\n}\r\n",
        ];
        for text in texts {
            let connected = with_entry(text, "/opt/owo").unwrap();
            let parsed: Value = serde_json::from_str(&connected).unwrap();
            assert_eq!(
                parsed[SERVERS][NAME],
                json!({ "command": "/opt/owo", "args": ["mcp"], "timeoutSeconds": 1800 })
            );
            assert_eq!(without_entry(&connected).unwrap(), text, "{text:?}");
        }
        // An empty `mcpServers` at the end matches the shape created here, so
        // removing the only entry removes the empty object too, as in skills.
        let only_empty = "{\n  \"mcpServers\": {}\n}\n";
        let connected = with_entry(only_empty, "/opt/owo").unwrap();
        assert_eq!(without_entry(&connected).unwrap(), "{}\n");
    }

    #[test]
    fn reconnect_keeps_extra_fields_and_updates_command_and_timeout() {
        let text = "{\n  \"mcpServers\": {\n    \"owo-git-agent\": {\n      \"command\": \"/old\",\n      \"args\": [\"old\"],\n      \"env\": { \"FOO\": \"bar\" }\n    }\n  }\n}\n";
        let changed = with_entry(text, "/new").unwrap();
        let parsed: Value = serde_json::from_str(&changed).unwrap();
        assert_eq!(
            parsed[SERVERS][NAME],
            json!({
                "command": "/new",
                "args": ["mcp"],
                "env": { "FOO": "bar" },
                "timeoutSeconds": 1800
            })
        );
        let timed = with_timeout(text).unwrap();
        let parsed: Value = serde_json::from_str(&timed).unwrap();
        assert_eq!(parsed[SERVERS][NAME]["command"], "/old");
        assert_eq!(parsed[SERVERS][NAME]["timeoutSeconds"], 1800);
    }

    #[test]
    fn empty_file_gets_a_valid_config_and_leaves_empty_object_on_disconnect() {
        assert_eq!(without_entry("").unwrap(), "");
        let connected = with_entry("", "/opt/owo").unwrap();
        let parsed: Value = serde_json::from_str(&connected).unwrap();
        assert_eq!(
            parsed,
            json!({ "mcpServers": { "owo-git-agent": { "command": "/opt/owo", "args": ["mcp"], "timeoutSeconds": 1800 } } })
        );
        assert_eq!(without_entry(&connected).unwrap(), "{}\n");
    }

    #[test]
    fn leaves_unreadable_settings_alone() {
        for broken in [
            "{",
            "// comment\n{}",
            "[]",
            "{\"mcpServers\": []}",
            "{\"mcpServers\": {\"owo-git-agent\": 3}}",
        ] {
            assert_eq!(with_entry(broken, "/opt/owo"), None, "{broken}");
            assert_eq!(with_timeout(broken), None, "{broken}");
        }
        for broken in [
            "{",
            "[]",
            "{\"mcpServers\": []}",
            "{\"mcpServers\": {\"owo-git-agent\": 3}}",
        ] {
            assert_eq!(without_entry(broken), None, "{broken}");
        }
    }

    #[test]
    fn reads_timeout_seconds_as_antigravity_documents_it() {
        assert_eq!(limit_in(&json!({})), None);
        assert_eq!(limit_in(&json!({ "timeoutSeconds": 0 })), None);
        assert_eq!(limit_in(&json!({ "timeoutSeconds": -1 })), Some(u64::MAX));
        assert_eq!(limit_in(&json!({ "timeoutSeconds": 0.5 })), Some(1));
        assert_eq!(limit_in(&json!({ "timeoutSeconds": 120 })), Some(120));
        assert_eq!(limit_in(&json!({ "timeoutSeconds": 1800 })), Some(1800));
        assert_eq!(limit_in(&json!({ "timeoutSeconds": "1800" })), None);
    }
}
