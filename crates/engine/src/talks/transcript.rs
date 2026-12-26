//! Reads one conversation completely, to show it. The formats are internal to
//! the agents and can change, so whatever is not understood is skipped.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use owo_git_domain::board::Agent;
use owo_git_domain::board::transcript::{Role, Said, Transcript};
use serde_json::Value;

use super::each_line_of;
use super::words::{self, Words};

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
            files.len() == 1 || is_new(event)
        })?;
        known.extend(own);
    }
    Ok(talk.messages)
}

fn read(
    talk: &mut Transcript,
    path: &Path,
    agent: Agent,
    helps: bool,
    mut is_wanted: impl FnMut(&Value) -> bool,
) -> std::io::Result<()> {
    each_line_of(path, |line| {
        // Results of tools are nearly all of a file and are not shown.
        let bulk = line.contains("\"type\":\"tool_result\"") || line.contains("_call_output\"");
        if !bulk
            && let Ok(event) = serde_json::from_str::<Value>(line)
            && is_wanted(&event)
        {
            match agent {
                Agent::Claude => claude(talk, &event, helps),
                Agent::Codex => codex(talk, &event),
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

fn codex(talk: &mut Transcript, event: &Value) {
    let at = event["timestamp"].as_str().unwrap_or_default();
    let payload = &event["payload"];
    match (payload["type"].as_str(), payload["role"].as_str()) {
        (Some("message"), Some("user")) => {
            if let Some(text) = super::codex::request(&texts(&payload["content"])) {
                talk.say(Role::User, at, &text);
            }
        }
        (Some("message"), Some("assistant")) => {
            talk.say(Role::Agent, at, &texts(&payload["content"]));
        }
        (Some("function_call" | "custom_tool_call"), _) => {
            talk.use_tool(at, payload["name"].as_str().unwrap_or_default());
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
