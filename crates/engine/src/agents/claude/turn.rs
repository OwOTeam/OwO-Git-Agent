//! Follows one turn after the other, and carries the orders to Claude Code.

use std::collections::BTreeMap;
use std::time::Duration;

use owo_git_domain::task::Outcome;
use owo_git_domain::usage::Tokens;
use serde_json::{Value, json};
use tempfile::NamedTempFile;
use tokio::sync::mpsc;

use super::super::process::Talking;
use super::super::{End, Event, Order, brief};

/// Then the connection is most likely broken. Claude Code itself would go on
/// for minutes without a word.
const TRIES: u64 = 3;
/// After this, a turn that does not stop is ended with its process.
const STOP_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct Run {
    conversation: String,
    /// The user has ended the turn.
    stopping: bool,
    /// Claude Code adds up over the whole process.
    counted: BTreeMap<String, Tokens>,
}

impl Run {
    pub async fn run(
        mut self,
        mut talking: Talking,
        // Deleted when the process no longer needs it.
        _servers: NamedTempFile,
        mut orders: mpsc::Receiver<Order>,
        events: mpsc::Sender<Event>,
    ) {
        let never = Duration::from_secs(u64::from(u32::MAX));
        let mut deadline = Box::pin(tokio::time::sleep(never));
        loop {
            tokio::select! {
                order = orders.recv() => {
                    let message = match order {
                        // Nobody holds the session any more.
                        None => return,
                        Some(Order::Say(text)) => {
                            self.stopping = false;
                            json!({ "type": "user", "message": { "role": "user", "content": text } })
                        }
                        Some(Order::Stop) => {
                            self.stopping = true;
                            deadline = Box::pin(tokio::time::sleep(STOP_TIMEOUT));
                            json!({ "type": "control_request", "request_id": "stop",
                                "request": { "subtype": "interrupt" } })
                        }
                        // The answer goes through the tool.
                        Some(Order::Answer { .. }) => continue,
                    };
                    // If it fails, the process has ended, and `next` says why.
                    let _ = talking.send(&message).await;
                }
                () = &mut deadline => {
                    // The process ends with this function. `resume` goes on.
                    let _ = events.send(Event::Ended(End::Stopped)).await;
                    return;
                }
                message = talking.next() => {
                    let Some(message) = message else {
                        let end = if self.stopping {
                            End::Stopped
                        } else {
                            End::failed("agent_failed", talking.last_words().await)
                        };
                        let _ = events.send(Event::Ended(end)).await;
                        return;
                    };
                    let found = self.read(&message);
                    let mut broken = false;
                    for event in found {
                        if matches!(event, Event::Ended(_)) {
                            deadline = Box::pin(tokio::time::sleep(never));
                        }
                        broken |= matches!(event, Event::Ended(End::Failed { code: "agent_unreachable", .. }));
                        if events.send(event).await.is_err() {
                            return;
                        }
                    }
                    if broken {
                        return;
                    }
                }
            }
        }
    }

    fn read(&mut self, message: &Value) -> Vec<Event> {
        // What helpers of the agent say belongs to the tool that began them.
        if message["parent_tool_use_id"].is_string() {
            return Vec::new();
        }
        let kind = message["type"].as_str().unwrap_or_default();
        match (kind, message["subtype"].as_str().unwrap_or_default()) {
            ("system", "init") => {
                let id = message["session_id"].as_str().unwrap_or_default();
                if id.is_empty() || id == self.conversation {
                    return Vec::new();
                }
                self.conversation = id.to_owned();
                vec![Event::Known(id.to_owned())]
            }
            // Without a status, not even an answer came.
            ("system", "api_retry")
                if message["error_status"].is_null()
                    && message["attempt"].as_u64() >= Some(TRIES) =>
            {
                vec![Event::Ended(End::failed("agent_unreachable", ""))]
            }
            ("assistant", _) => blocks(message).filter_map(said).collect(),
            ("user", _) => blocks(message).filter_map(returned).collect(),
            ("result", subtype) => {
                let mut events = self.used(&message["modelUsage"]);
                events.push(Event::Ended(self.ended(subtype, message)));
                events
            }
            _ => Vec::new(),
        }
    }

    fn used(&mut self, models: &Value) -> Vec<Event> {
        let mut events = Vec::new();
        for (model, usage) in models.as_object().into_iter().flatten() {
            let count = |name: &str| usage[name].as_u64().unwrap_or(0);
            let now = Tokens {
                input: count("inputTokens"),
                cached: count("cacheReadInputTokens"),
                cache_write: count("cacheCreationInputTokens"),
                output: count("outputTokens"),
            };
            let before = self.counted.insert(model.clone(), now).unwrap_or_default();
            let tokens = Tokens {
                input: now.input.saturating_sub(before.input),
                cached: now.cached.saturating_sub(before.cached),
                cache_write: now.cache_write.saturating_sub(before.cache_write),
                output: now.output.saturating_sub(before.output),
            };
            if tokens != Tokens::default() {
                let model = model.clone();
                events.push(Event::Used {
                    model,
                    tokens,
                    total: None,
                });
            }
        }
        events
    }

    fn ended(&mut self, subtype: &str, message: &Value) -> End {
        if std::mem::take(&mut self.stopping) {
            return End::Stopped;
        }
        if subtype == "success" && message["is_error"] != true {
            return End::Done;
        }
        let code = match message["api_error_status"].as_u64() {
            Some(401 | 403) => "agent_signed_out",
            Some(429) => "agent_limit_reached",
            _ => "agent_failed",
        };
        let detail = message["result"]
            .as_str()
            .or_else(|| message["errors"][0].as_str());
        End::failed(code, detail.unwrap_or(subtype))
    }
}

fn blocks(message: &Value) -> impl Iterator<Item = &Value> {
    message["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
}

fn said(block: &Value) -> Option<Event> {
    match block["type"].as_str()? {
        "text" => {
            let text = block["text"].as_str()?;
            (!text.trim().is_empty()).then(|| Event::Text(text.to_owned()))
        }
        "tool_use" => {
            let name = block["name"].as_str()?;
            // The plan is something to read. The answer comes from `approve`.
            if let ("ExitPlanMode", Some(plan)) = (name, block["input"]["plan"].as_str()) {
                return Some(Event::Text(plan.to_owned()));
            }
            Some(Event::Tool {
                id: block["id"].as_str()?.to_owned(),
                name: name.to_owned(),
                about: about(&block["input"]),
            })
        }
        _ => None,
    }
}

fn returned(block: &Value) -> Option<Event> {
    let id = block["tool_use_id"].as_str()?.to_owned();
    let failed = block["is_error"] == true;
    let outcome = if failed {
        Outcome::Failed
    } else {
        Outcome::Done
    };
    Some(Event::ToolEnded { id, outcome })
}

/// What a tool is used for: the command, the path, or what it looks for. Each
/// tool has names of its own, so the most telling one that is there is taken.
pub fn about(input: &Value) -> String {
    brief(subject(input))
}

/// The same without cutting anything off, for whoever has to decide about it.
pub fn subject(input: &Value) -> &str {
    const NAMES: [&str; 9] = [
        "command",
        "file_path",
        "notebook_path",
        "path",
        "pattern",
        "url",
        "query",
        "description",
        "plan",
    ];
    let found = NAMES.iter().find_map(|name| input[name].as_str());
    found.unwrap_or_default().trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_a_turn() {
        let mut run = Run::default();
        let init = json!({ "type": "system", "subtype": "init", "session_id": "s" });
        assert_eq!(run.read(&init), [Event::Known("s".into())]);
        // It comes again with every turn.
        assert!(run.read(&init).is_empty());
        let message = json!({ "type": "assistant", "message": { "content": [
            { "type": "thinking", "thinking": "hm" },
            { "type": "text", "text": "I look." },
            { "type": "tool_use", "id": "t", "name": "Read", "input": { "file_path": "/a.rs" } },
        ] } });
        assert_eq!(
            run.read(&message),
            [
                Event::Text("I look.".into()),
                Event::Tool {
                    id: "t".into(),
                    name: "Read".into(),
                    about: "/a.rs".into()
                }
            ]
        );
        let back = json!({ "type": "user", "message": { "content": [
            { "type": "tool_result", "tool_use_id": "t", "is_error": true, "content": "no" }] } });
        assert_eq!(
            run.read(&back),
            [Event::ToolEnded {
                id: "t".into(),
                outcome: Outcome::Failed
            }]
        );
        let mut helper = message.clone();
        helper["parent_tool_use_id"] = json!("t");
        assert!(run.read(&helper).is_empty());
    }

    #[test]
    fn counts_each_turn_once() {
        let mut run = Run::default();
        let result = |input: u64| {
            json!({ "type": "result", "subtype": "success", "is_error": false,
                "modelUsage": { "m": { "inputTokens": input, "outputTokens": 1 } } })
        };
        let input = |events: &[Event]| match &events[0] {
            Event::Used { tokens, .. } => tokens.input,
            _ => 0,
        };
        assert_eq!(input(&run.read(&result(100))), 100);
        assert_eq!(input(&run.read(&result(130))), 30);
        // Nothing was used, so there is only the end.
        assert_eq!(run.read(&result(130)), [Event::Ended(End::Done)]);
    }

    #[test]
    fn tells_a_stop_from_a_failure() {
        let mut run = Run {
            stopping: true,
            ..Run::default()
        };
        let cut =
            json!({ "type": "result", "subtype": "error_during_execution", "is_error": true });
        assert_eq!(run.read(&cut), [Event::Ended(End::Stopped)]);
        assert_eq!(
            run.read(&cut),
            [Event::Ended(End::failed(
                "agent_failed",
                "error_during_execution"
            ))]
        );
        let retry = |attempt: u64, status: Value| json!({ "type": "system", "subtype": "api_retry", "attempt": attempt, "error_status": status });
        assert!(run.read(&retry(1, Value::Null)).is_empty());
        assert!(run.read(&retry(5, json!(529))).is_empty());
        assert_eq!(
            run.read(&retry(3, Value::Null)),
            [Event::Ended(End::failed("agent_unreachable", ""))]
        );
    }
}
