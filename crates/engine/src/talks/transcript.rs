//! Reads one conversation completely, to show it. The formats are internal to
//! the agents and can change, so whatever is not understood is skipped.

mod codex;

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use owo_git_domain::board::Agent;
use owo_git_domain::board::transcript::{Role, Said, Transcript};
use serde_json::Value;

use super::each_line_of;
use super::words::{self, Words};
use codex::Tools;

/// The file of a helper. Everything in it is marked as beside the conversation,
/// and in other files such lines are left out.
pub fn of_helper(path: &Path, agent: Agent) -> std::io::Result<Vec<Said>> {
    let mut talk = Transcript::default();
    read(&mut talk, path, agent, true, |_| true)?;
    Ok(talk.messages)
}

/// A conversation with all its files, the oldest first. A new file begins with a
/// copy of the last messages, and each of them is there once.
pub fn whole(files: &[PathBuf], agent: Agent) -> std::io::Result<Vec<Said>> {
    together(files, agent, false)
}

/// A tool has no use for a record's summaries, errors or tool calls.
pub(super) fn shared(files: &[PathBuf], agent: Agent) -> std::io::Result<Vec<Said>> {
    together(files, agent, true)
}

fn together(files: &[PathBuf], agent: Agent, sharing: bool) -> std::io::Result<Vec<Said>> {
    let mut talk = Transcript::default();
    let mut known: HashSet<u64> = HashSet::new();
    for file in files {
        let mut own = Vec::new();
        talk.turn_over();
        // Only one file has nothing to compare.
        let mut is_new = |event: &Value| {
            let signs = signs(event);
            let is_known = signs.iter().flatten().any(|sign| known.contains(sign));
            own.extend(signs.into_iter().flatten());
            !is_known
        };
        read(&mut talk, file, agent, false, |event| {
            (files.len() == 1 || is_new(event)) && (!sharing || words_only(agent, event))
        })?;
        known.extend(own);
    }
    Ok(talk.messages)
}

/// Keep only known text blocks. In particular a block merely having a
/// `text` field does not mean that it was said to the user.
fn words_only(agent: Agent, event: &mut Value) -> bool {
    let message = match agent {
        Agent::Claude => {
            if event["isCompactSummary"] == true
                || event["isApiErrorMessage"] == true
                || event["message"]["model"] == "<synthetic>"
            {
                return false;
            }
            event.get_mut("message")
        }
        Agent::Codex => {
            if event["type"] != "response_item"
                || event["payload"]["type"] != "message"
                || event["payload"]["channel"] == "analysis"
                || event["payload"]["phase"] == "analysis"
            {
                return false;
            }
            event.get_mut("payload")
        }
    };
    let Some(content) = message.and_then(|message| message.get_mut("content")) else {
        return false;
    };
    if let Some(blocks) = content.as_array_mut() {
        blocks.retain(|block| {
            matches!(
                (agent, block["type"].as_str()),
                (Agent::Claude, Some("text")) | (Agent::Codex, Some("input_text" | "output_text"))
            )
        });
    }
    if agent == Agent::Claude && event["type"] == "user" {
        let content = &event["message"]["content"];
        let text = content
            .as_str()
            .map_or_else(|| texts(content), str::to_owned);
        return words::letter(&text).is_none();
    }
    true
}

fn read(
    talk: &mut Transcript,
    path: &Path,
    agent: Agent,
    helps: bool,
    mut is_wanted: impl FnMut(&mut Value) -> bool,
) -> std::io::Result<()> {
    let mut tools = Tools::default();
    each_line_of(path, |line| {
        if agent == Agent::Codex && tools.finished(talk, line) {
            return true;
        }
        // Results of tools are nearly all of a file and are not shown.
        let bulk = line.contains("\"type\":\"tool_result\"") || line.contains("_call_output\"");
        if !bulk
            && let Ok(mut event) = serde_json::from_str::<Value>(line)
            && is_wanted(&mut event)
        {
            match agent {
                Agent::Claude => claude(talk, &event, helps),
                Agent::Codex => tools.take(talk, &event),
            }
        }
        true
    })
}

/// What a line has in common with its copy: its id, and its words with their
/// time. An answer has several lines with one id, so there the words count, too.
fn signs(event: &Value) -> [Option<u64>; 2] {
    let sign = |parts: &[&str]| {
        let mut hasher = DefaultHasher::new();
        parts.hash(&mut hasher);
        hasher.finish()
    };
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let kind = text(&event["type"]);
    if !matches!(&kind[..], "user" | "assistant") {
        return [None, None];
    }
    let words = event["message"]["content"].to_string();
    let id = match &kind[..] {
        "assistant" => event["message"]["id"]
            .as_str()
            .map(|id| sign(&[id, &words])),
        _ => event["uuid"].as_str().map(|id| sign(&[id])),
    };
    let time = text(&event["timestamp"]);
    let timed = (!time.is_empty()).then(|| sign(&[&kind, &time, &words]));
    [id, timed]
}

fn claude(talk: &mut Transcript, event: &Value, helps: bool) {
    let hidden = |name: &str| event[name].as_bool() == Some(true);
    if (hidden("isSidechain") && !helps) || hidden("isMeta") {
        return;
    }
    let at = event["timestamp"].as_str().unwrap_or_default();
    let content = &event["message"]["content"];
    match event["type"].as_str() {
        Some("user") => {
            let from = event["origin"]["kind"].as_str();
            if from.is_some_and(|from| from != "human") {
                return;
            }
            let text = match content {
                Value::String(text) => text.clone(),
                _ => texts(content),
            };
            match words::claude(&text, hidden("isCompactSummary")) {
                Words::User(text) => talk.say(Role::User, at, &text),
                // What it sums up is in no file that is left.
                Words::Summary(text) if talk.messages.is_empty() => {
                    talk.say(Role::Agent, at, &text);
                }
                _ => {}
            }
        }
        Some("assistant") => {
            for block in content.as_array().into_iter().flatten() {
                match block["type"].as_str() {
                    Some("text") => {
                        talk.say(Role::Agent, at, block["text"].as_str().unwrap_or_default());
                    }
                    Some("tool_use") => {
                        talk.use_tool(at, block["name"].as_str().unwrap_or_default());
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn texts(content: &Value) -> String {
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let texts = blocks.iter().filter_map(|block| block["text"].as_str());
    texts.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_words_and_names_of_tools_but_not_their_results() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("x.jsonl");
        let lines = [
            r#"{"type":"user","timestamp":"1","message":{"content":"fix it"}}"#,
            r#"{"type":"assistant","timestamp":"2","message":{"content":[{"type":"text","text":"Looking"},{"type":"tool_use","name":"Bash","input":{"command":"secret"}}]}}"#,
            r#"{"type":"user","timestamp":"3","message":{"content":[{"type":"tool_result","content":"bulk"}]}}"#,
            r#"{"type":"user","timestamp":"4","isMeta":true,"message":{"content":"hidden"}}"#,
            "not json",
            r#"{"type":"assistant","timestamp":"5","message":{"content":[{"type":"text","text":"Done"}]}}"#,
        ];
        std::fs::write(&file, lines.join("\n")).unwrap();
        let said = whole(&[file], Agent::Claude).unwrap();
        let short: Vec<_> = said.iter().map(|said| said.text.as_str()).collect();
        assert_eq!(short, ["fix it", "Looking\n\nDone"]);
        assert_eq!(said[1].tools[0].name, "Bash");
    }

    #[test]
    fn counts_the_tools_of_a_script_once() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("x.jsonl");
        let read = |lines: &[&str]| {
            std::fs::write(&file, lines.join("\n")).unwrap();
            let said = whole(std::slice::from_ref(&file), Agent::Codex).unwrap();
            let tools = said.into_iter().flat_map(|said| said.tools);
            tools
                .map(|tool| (tool.name, tool.count))
                .collect::<Vec<_>>()
        };
        let named = |all: &[(&str, u32)]| {
            let all = all.iter().map(|(name, count)| ((*name).to_owned(), *count));
            all.collect::<Vec<_>>()
        };
        let new = r#"{"type":"session_meta","timestamp":"2026-12-27T10:00:00.000Z","payload":{"id":"x","cli_version":"0.180.0","history_mode":"paginated"}}"#;
        let old = r#"{"type":"session_meta","timestamp":"2026-12-27T10:00:00.000Z","payload":{"id":"x","cli_version":"0.155.0","history_mode":"paginated"}}"#;
        let script = r#"{"type":"response_item","timestamp":"2026-12-27T10:00:01.000Z","payload":{"type":"custom_tool_call","name":"exec","call_id":"c1","input":"await tools.exec_command({cmd: \"ls\"}); await tools.mcp__a__find({}); await tools.view_image({});"}}"#;
        let wait = r#"{"type":"response_item","timestamp":"2026-12-27T10:00:02.000Z","payload":{"type":"function_call","name":"wait","call_id":"c2","arguments":"{\"cell_id\":\"1\"}"}}"#;
        let ran = r#"{"type":"event_msg","timestamp":"2026-12-27T10:00:03.000Z","payload":{"type":"item_completed","started_at_ms":1,"completed_at_ms":2,"item":{"type":"CommandExecution","id":"exec-1","command":["/bin/bash","-lc","ls"],"status":"completed","exit_code":0}}}"#;
        let found = r#"{"type":"event_msg","timestamp":"2026-12-27T10:00:03.000Z","payload":{"type":"item_completed","completed_at_ms":2,"item":{"type":"McpToolCall","id":"exec-2","server":"a","tool":"find","arguments":{},"status":"completed"}}}"#;
        let direct = r#"{"type":"response_item","timestamp":"2026-12-27T10:00:04.000Z","payload":{"type":"function_call","name":"exec_command","call_id":"exec-1","arguments":"{}"}}"#;

        let once = named(&[("view_image", 1), ("exec_command", 1), ("find", 1)]);
        assert_eq!(read(&[new, script, wait, ran, found]), once);
        // A loop can run it more often than it stands there.
        let more = ran.replace("exec-1", "exec-3");
        let twice = named(&[("view_image", 1), ("exec_command", 2), ("find", 1)]);
        assert_eq!(read(&[new, script, ran, &more, found]), twice);
        // An older version only has the script.
        let before = named(&[("exec_command", 1), ("view_image", 1), ("find", 1)]);
        assert_eq!(read(&[old, script, found]), before);
        // It went on with a newer one.
        assert_eq!(read(&[old, script, ran, found]), before);
        // Without a script, the call and its end have the same id.
        assert_eq!(read(&[new, direct, ran]), named(&[("exec_command", 1)]));
    }

    #[test]
    fn a_conversation_with_two_files_is_read_as_one() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str, lines: &[&str]| {
            let file = folder.path().join(name);
            std::fs::write(&file, lines.join("\n")).unwrap();
            file
        };
        let shared = [
            r#"{"type":"user","uuid":"u3","timestamp":"3","message":{"content":"more"}}"#,
            r#"{"type":"assistant","timestamp":"4","message":{"id":"m4","content":[{"type":"text","text":"Yes"}]}}"#,
            r#"{"type":"assistant","timestamp":"5","message":{"id":"m4","content":[{"type":"tool_use","name":"Read","input":{}}]}}"#,
        ];
        let first = [
            r#"{"type":"user","uuid":"u1","timestamp":"1","message":{"content":"fix it"}}"#,
            r#"{"type":"assistant","timestamp":"2","message":{"id":"m2","content":[{"type":"text","text":"Done"}]}}"#,
        ];
        let summary = r#"{"type":"user","uuid":"s","timestamp":"6","isCompactSummary":true,"message":{"content":"It was about a list"}}"#;
        let own = [
            r#"{"type":"user","uuid":"u7","timestamp":"7","message":{"content":"more"}}"#,
            r#"{"type":"assistant","timestamp":"8","message":{"id":"m8","content":[{"type":"text","text":"Yes"}]}}"#,
        ];
        let old = file("old.jsonl", &[&first[..], &shared].concat());
        let new = file("new.jsonl", &[&[summary][..], &shared, &own].concat());
        let said = whole(&[old, new], Agent::Claude).unwrap();
        let short = said.iter().map(|said| (&said.text[..], said.new_file));
        assert_eq!(
            short.collect::<Vec<_>>(),
            [
                ("fix it", false),
                ("Done", false),
                ("more", false),
                ("Yes", false),
                ("more", true),
                ("Yes", false)
            ]
        );
        assert_eq!(said[3].tools[0].count, 1);
    }
}
