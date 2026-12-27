//! What an agent tells its hooks, reduced to a step. This runs in the program
//! of the hook, so nothing else of the message ever leaves that program.
//!
//! Fields as documented on 2026-12-25: code.claude.com/docs/en/hooks and
//! learn.chatgpt.com/docs/hooks.

use std::path::Path;

use owo_git_domain::board::Agent;
use owo_git_domain::follow::{Deed, File, Happened, Reason, Step, Who};
use owo_git_domain::git_command::{Effect, Operation, effect};
use owo_git_domain::work::What;
use owo_git_domain::work::line::Line;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

use crate::talks::{CODEX_ASKS, changed, server_tool, what};

/// Whatever has no place in here is passed over while reading: what the user
/// asked for, what a tool gave back, the last words of the agent.
#[derive(Deserialize)]
struct Event {
    hook_event_name: String,
    session_id: String,
    #[serde(default)]
    cwd: String,
    agent_id: Option<String>,
    tool_name: Option<String>,
    tool_use_id: Option<String>,
    /// Only looked at, and dropped again.
    #[serde(default)]
    tool_input: Value,
    #[serde(default)]
    background_tasks: Vec<IgnoredAny>,
    /// One of a few words after an error of the service. After a tool that
    /// failed it is a text, which is not used.
    error: Option<Value>,
}

/// `None` for what is no message of a hook, or says nothing about the state.
/// `at` is in milliseconds since 1970: the messages have no time of their own.
pub fn step(agent: Agent, message: &[u8], at: i64) -> Option<Step> {
    let event: Event = serde_json::from_slice(message).ok()?;
    let deed = || {
        let name = event.tool_name.as_deref()?;
        Some(deed(name, &event.tool_input, Path::new(&event.cwd)))
    };
    let what = match &event.hook_event_name[..] {
        "UserPromptSubmit" => Happened::Asked,
        "PreToolUse" => Happened::Began {
            id: event.tool_use_id.clone()?,
            deed: deed()?,
        },
        "PermissionRequest" => Happened::Wants { deed: deed()? },
        "PostToolUse" | "PostToolUseFailure" | "PermissionDenied" => Happened::Ended {
            id: event.tool_use_id.clone()?,
        },
        "SubagentStart" => Happened::HelperBegan,
        "SubagentStop" => Happened::HelperEnded,
        "Stop" => Happened::Rested {
            background: event.background_tasks.len(),
        },
        "StopFailure" => Happened::Broke {
            why: reason(event.error.as_ref().and_then(Value::as_str)),
        },
        "Interrupt" => Happened::Stopped,
        "SessionEnd" => Happened::Left,
        _ => return None,
    };
    // These are about a helper, and mean nothing without one.
    let is_helper = matches!(what, Happened::HelperBegan | Happened::HelperEnded);
    if is_helper && event.agent_id.is_none() {
        return None;
    }
    let who = Who {
        agent,
        talk: event.session_id,
        helper: event.agent_id,
    };
    let folder = event.cwd;
    Some(Step {
        who,
        at,
        folder,
        what,
    })
}

fn reason(error: Option<&str>) -> Reason {
    match error {
        Some("rate_limit" | "billing_error") => Reason::Limit,
        Some(
            "authentication_failed"
            | "oauth_org_not_allowed"
            | "account_on_hold"
            | "cloud_credential_error",
        ) => Reason::Login,
        Some("server_error" | "invalid_request" | "model_not_found" | "max_output_tokens") => {
            Reason::Service
        }
        _ => Reason::Unknown,
    }
}

fn deed(name: &str, input: &Value, folder: &Path) -> Deed {
    match name {
        "Read" | "Grep" | "Glob" | "LS" | "NotebookRead" => return Deed::Reads,
        "WebSearch" | "WebFetch" => return Deed::LooksUp,
        "AskUserQuestion" | CODEX_ASKS => return Deed::Questions,
        "ExitPlanMode" => return Deed::ShowsPlan,
        "TodoWrite" | "TaskCreate" | "TaskUpdate" | "update_plan" => return Deed::Plans,
        "apply_patch" => {
            let patch = input["command"].as_str().unwrap_or_default();
            return edits(changed(patch, folder));
        }
        _ => {}
    }
    if let Some((server, tool)) = server_tool(name) {
        // Two of them mean more than their names.
        return match what(name, input) {
            What::Told { .. } => Deed::Tells,
            What::Started { .. } => Deed::HandsOut,
            _ => Deed::Calls { server, tool },
        };
    }
    match what(name, input) {
        What::Edited { path, .. } => {
            let path = folder.join(path).to_string_lossy().into_owned();
            edits(vec![path])
        }
        What::Ran { category, .. } => Deed::Runs {
            category,
            operation: input["command"].as_str().and_then(operation),
        },
        What::Started { .. } => Deed::HandsOut,
        What::Told { .. } => Deed::Tells,
        What::Loaded { skill } => Deed::Loads { skill },
        _ => Deed::Uses {
            tool: name.to_owned(),
        },
    }
}

fn edits(paths: Vec<String>) -> Deed {
    let files = paths.into_iter();
    let files = files.map(|path| File { folder: None, path });
    Deed::Edits {
        files: files.collect(),
    }
}

/// The last change with Git in a line. Only for a page to show, never to decide
/// whether something may run.
fn operation(command: &str) -> Option<Operation> {
    let commands = Line::read(command).commands;
    let mut changes = commands.into_iter().filter_map(|words| {
        let words: Vec<String> = words.into_iter().map(|word| word.text).collect();
        let (program, rest) = words.split_first()?;
        let is_git = Path::new(program).file_stem()? == "git";
        match effect(rest) {
            Effect::Does(operation) if is_git => Some(operation),
            _ => None,
        }
    });
    changes.next_back()
}

#[cfg(test)]
mod tests {
    use owo_git_domain::work::category::Category;
    use serde_json::json;

    use super::*;

    const SECRET: &str = "hunter2";

    fn read(agent: Agent, message: &Value) -> Option<Step> {
        step(agent, message.to_string().as_bytes(), 5)
    }

    fn began(agent: Agent, name: &str, input: Value) -> Deed {
        let message = json!({
            "hook_event_name": "PreToolUse", "session_id": "a", "cwd": "/p",
            "tool_name": name, "tool_use_id": "1", "tool_input": input,
        });
        match read(agent, &message).unwrap().what {
            Happened::Began { deed, .. } => deed,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nothing_that_was_said_or_done_leaves_the_hook() {
        // Every field of both documentations that can hold words.
        for name in [
            "UserPromptSubmit",
            "PreToolUse",
            "PermissionRequest",
            "PermissionDenied",
            "PostToolUse",
            "PostToolUseFailure",
            "SubagentStart",
            "SubagentStop",
            "Stop",
            "StopFailure",
            "Interrupt",
            "SessionEnd",
        ] {
            for (tool, input) in [
                (
                    "Bash",
                    json!({ "command": format!("TOKEN={SECRET} cargo test"), "description": SECRET }),
                ),
                ("Write", json!({ "file_path": "/p/a", "content": SECRET })),
                (
                    "Edit",
                    json!({ "file_path": "/p/a", "old_string": SECRET, "new_string": SECRET }),
                ),
                ("Read", json!({ "file_path": SECRET })),
                ("WebFetch", json!({ "url": SECRET, "prompt": SECRET })),
                ("Agent", json!({ "description": SECRET, "prompt": SECRET })),
                (
                    "AskUserQuestion",
                    json!({ "questions": [{ "question": SECRET }] }),
                ),
                (CODEX_ASKS, json!({ "questions": [{ "question": SECRET }] })),
                ("mcp__a__b", json!({ "text": SECRET })),
                (
                    "mcp__x__start_session",
                    json!({ "title": SECRET, "prompt": SECRET }),
                ),
                ("SendMessage", json!({ "to": SECRET, "message": SECRET })),
                ("Unheard", json!({ "text": SECRET })),
                (
                    "apply_patch",
                    json!({ "command": format!("*** Begin Patch\n*** Add File: a\n+{SECRET}\n") }),
                ),
            ] {
                let message = json!({
                    "hook_event_name": name, "session_id": "a", "cwd": "/p", "agent_id": "h",
                    "tool_name": tool, "tool_use_id": "1", "tool_input": input,
                    "transcript_path": SECRET, "prompt": SECRET, "tool_response": { "stdout": SECRET },
                    "last_assistant_message": SECRET, "error": SECRET, "error_details": SECRET,
                    "background_tasks": [{ "id": "1", "description": SECRET }],
                    "agent_transcript_path": SECRET, "message": SECRET, "attachments": [SECRET],
                });
                for agent in [Agent::Claude, Agent::Codex] {
                    let step = read(agent, &message).unwrap();
                    let sent = serde_json::to_string(&step).unwrap();
                    assert!(!sent.contains(SECRET), "{name} {tool}: {sent}");
                }
            }
        }
    }

    #[test]
    fn names_the_files_and_the_kind_of_a_command() {
        let file = |path: &str| File {
            folder: None,
            path: path.to_owned(),
        };
        let files = vec![file("/p/src/a.rs")];
        let edit = json!({ "file_path": "/p/src/a.rs" });
        assert_eq!(began(Agent::Claude, "Edit", edit), Deed::Edits { files });
        let patch = "*** Begin Patch\n*** Update File: src/a.rs\n@@\n*** Add File: /q/b\n";
        let inside = std::path::Path::new("/p").join("src/a.rs");
        let files = vec![file(&inside.to_string_lossy()), file("/q/b")];
        assert_eq!(
            began(Agent::Codex, "apply_patch", json!({ "command": patch })),
            Deed::Edits { files }
        );
        for (command, category, operation) in [
            ("cargo test", Category::Test, None),
            (
                "cargo test && git commit -m x",
                Category::Test,
                Some(Operation::Commit),
            ),
            (
                "git add a; git -C /p push origin main",
                Category::Other,
                Some(Operation::Push),
            ),
            ("git status", Category::Other, None),
            ("echo git push", Category::Other, None),
        ] {
            assert_eq!(
                began(Agent::Claude, "Bash", json!({ "command": command })),
                Deed::Runs {
                    category,
                    operation
                },
                "{command}"
            );
        }
        let (server, tool) = ("github".to_owned(), "list".to_owned());
        assert_eq!(
            began(Agent::Codex, "mcp__github__list", json!({})),
            Deed::Calls { server, tool }
        );
    }

    #[test]
    fn knows_who_it_was_and_how_it_ended() {
        let message =
            |name: &str| json!({ "hook_event_name": name, "session_id": "a", "cwd": "/p" });
        let what = |message: &Value| read(Agent::Claude, message).map(|step| step.what);
        let mut helper = message("SubagentStop");
        assert_eq!(what(&helper), None);
        helper["agent_id"] = json!("h");
        let step = read(Agent::Claude, &helper).unwrap();
        assert_eq!(step.who.helper.as_deref(), Some("h"));
        assert_eq!((step.what, step.at), (Happened::HelperEnded, 5));
        let mut stop = message("Stop");
        assert_eq!(what(&stop), Some(Happened::Rested { background: 0 }));
        stop["background_tasks"] = json!([{}, {}]);
        assert_eq!(what(&stop), Some(Happened::Rested { background: 2 }));
        for (error, why) in [
            (json!("rate_limit"), Reason::Limit),
            (json!("authentication_failed"), Reason::Login),
            (json!("server_error"), Reason::Service),
            (json!("something new"), Reason::Unknown),
            (json!(null), Reason::Unknown),
        ] {
            let mut failed = message("StopFailure");
            failed["error"] = error;
            assert_eq!(what(&failed), Some(Happened::Broke { why }));
        }
    }

    #[test]
    fn passes_over_what_it_does_not_know() {
        for message in [
            json!({}),
            json!([]),
            json!({ "hook_event_name": "SessionStart", "session_id": "a" }),
            json!({ "hook_event_name": "SomethingNew", "session_id": "a" }),
            json!({ "hook_event_name": "PreToolUse", "session_id": "a" }),
            json!({ "hook_event_name": "Stop" }),
        ] {
            assert_eq!(read(Agent::Claude, &message), None, "{message}");
        }
        assert_eq!(step(Agent::Codex, b"not json", 0), None);
    }
}
