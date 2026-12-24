//! Reads one conversation completely, to show it. The formats are internal to
//! the agents and can change, so whatever is not understood is skipped.

use std::path::Path;

use owo_git_domain::board::Agent;
use owo_git_domain::board::transcript::{Role, Said, Transcript};
use ruzstd::decoding::StreamingDecoder;
use serde_json::Value;

use super::words::{self, Words};
use super::{each_line, open};

pub fn read(path: &Path, agent: Agent) -> std::io::Result<Vec<Said>> {
    let mut talk = Transcript::default();
    let line = |line: &str| {
        // Results of tools are nearly all of a file and are not shown.
        let bulk = line.contains("\"type\":\"tool_result\"") || line.contains("_call_output\"");
        if !bulk && let Ok(event) = serde_json::from_str::<Value>(line) {
            match agent {
                Agent::Claude => claude(&mut talk, &event),
                Agent::Codex => codex(&mut talk, &event),
            }
        }
        true
    };
    let file = open(path)?;
    if path.extension().is_some_and(|ending| ending == "zst") {
        let file = StreamingDecoder::new(file).map_err(std::io::Error::other)?;
        each_line(file, line)?;
    } else {
        each_line(file, line)?;
    }
    Ok(talk.messages)
}

fn claude(talk: &mut Transcript, event: &Value) {
    let hidden = |name: &str| event[name].as_bool() == Some(true);
    if hidden("isSidechain") || hidden("isMeta") {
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
                // What it sums up is not in this file.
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
        let said = read(&file, Agent::Claude).unwrap();
        let short: Vec<_> = said.iter().map(|said| said.text.as_str()).collect();
        assert_eq!(short, ["fix it", "Looking\n\nDone"]);
        assert_eq!(said[1].tools[0].name, "Bash");
    }
}
