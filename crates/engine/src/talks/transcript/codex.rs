//! One line of Codex, for a conversation that is shown again. Newer versions
//! call their tools from a script, whose own name says nothing.

use std::collections::HashSet;

use owo_git_domain::board::transcript::{Role, Transcript};
use owo_git_domain::follow::records_commands;
use serde_json::Value;

use super::super::codex::request;
use super::super::log::codex::items::{self, Thing};
use super::super::log::codex::script;
use super::texts;

const COMMAND: &str = "exec_command";
const PATCH: &str = "apply_patch";

/// Which tools are counted already. What is over has a line of its own, and
/// that counts more than what a script was meant to do.
#[derive(Default)]
pub struct Tools {
    /// Calls without a script. Their end is told again with the same id.
    called: HashSet<String>,
    /// There is such a line for commands, too.
    hears: bool,
    /// So many commands of the last script were counted without one.
    counted: usize,
}

impl Tools {
    /// Whether this line says that something is over.
    pub fn finished(&mut self, talk: &mut Transcript, line: &str) -> bool {
        if !items::is_one(line) {
            return false;
        }
        let Some(one) = items::read(line).filter(|one| !self.called.contains(&one.id)) else {
            return true;
        };
        match one.thing {
            Thing::Ran { .. } => {
                self.hears = true;
                if self.counted > 0 {
                    self.counted -= 1;
                } else {
                    talk.use_tool(&one.at, COMMAND);
                }
            }
            Thing::Edited { .. } => talk.use_tool(&one.at, PATCH),
            Thing::Called { tool, .. } => talk.use_tool(&one.at, &tool),
        }
        true
    }

    pub fn take(&mut self, talk: &mut Transcript, event: &Value) {
        let at = event["timestamp"].as_str().unwrap_or_default();
        let payload = &event["payload"];
        if event["type"].as_str() == Some("session_meta") {
            let version = payload["cli_version"].as_str().unwrap_or_default();
            let is_new = payload["history_mode"].as_str() == Some("paginated");
            self.hears |= is_new && records_commands(version);
        }
        match (payload["type"].as_str(), payload["role"].as_str()) {
            (Some("message"), Some("user")) => {
                if let Some(text) = request(&texts(&payload["content"])) {
                    talk.say(Role::User, at, &text);
                }
            }
            (Some("message"), Some("assistant")) => {
                talk.say(Role::Agent, at, &texts(&payload["content"]));
            }
            (Some(kind @ ("function_call" | "custom_tool_call")), _) => {
                let name = payload["name"].as_str().unwrap_or_default();
                let input = payload["arguments"].as_str().unwrap_or_default();
                if name == "exec" && kind == "custom_tool_call" {
                    self.script(talk, at, payload["input"].as_str().unwrap_or_default());
                } else if name != "wait" || !input.contains("\"cell_id\"") {
                    let id = payload["call_id"].as_str().unwrap_or_default();
                    self.called.insert(id.to_owned());
                    talk.use_tool(at, name);
                }
            }
            _ => {}
        }
    }

    fn script(&mut self, talk: &mut Transcript, at: &str, source: &str) {
        let calls = script::calls(source);
        self.counted = 0;
        for call in &calls {
            match &call.tool[..] {
                COMMAND if self.hears => {}
                COMMAND => {
                    self.counted += 1;
                    talk.use_tool(at, COMMAND);
                }
                // These have such a line in every version.
                name if name == PATCH || name.starts_with("mcp__") => {}
                name => talk.use_tool(at, name),
            }
        }
        if calls.is_empty() {
            talk.use_tool(at, "exec");
        }
    }
}
