//! Follows one turn after the other, and carries the orders to Claude Code.

use std::time::Duration;

use owo_git_domain::agent_model::{AgentModel, was_replaced};
use owo_git_domain::task::Outcome;
use serde_json::{Value, json};
use tempfile::NamedTempFile;
use tokio::sync::mpsc;

use super::super::process::Talking;
use super::super::{End, Event, Order, brief};
use super::count::Counter;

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
    /// The model the user has chosen.
    wanted: Option<String>,
    /// The model that works, as last reported.
    works: String,
    /// Claude Code itself would go on, but nothing good can come of it.
    is_over: bool,
    /// The provider does not have this model for the user.
    refused: bool,
    counter: Counter,
}

impl Run {
    pub fn new(counter: Counter, wanted: Option<String>) -> Self {
        Run {
            counter,
            wanted,
            ..Run::default()
        }
    }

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
                    self.give_up(&events, End::Stopped).await;
                    return;
                }
                message = talking.next() => {
                    let Some(message) = message else {
                        let end = if self.stopping {
                            End::Stopped
                        } else {
                            End::failed("agent_failed", talking.last_words().await)
                        };
                        self.give_up(&events, end).await;
                        return;
                    };
                    self.counter.see_who_pays(&message).await;
                    let found = self.read(&message);
                    for event in found {
                        if self.is_over && let Event::Ended(end) = event {
                            self.give_up(&events, end).await;
                            return;
                        }
                        if matches!(event, Event::Ended(_)) {
                            deadline = Box::pin(tokio::time::sleep(never));
                        }
                        if events.send(event).await.is_err() {
                            return;
                        }
                    }
                }
            }
        }
    }

    /// Ends a turn that Claude Code itself did not end.
    async fn give_up(&mut self, events: &mpsc::Sender<Event>, end: End) {
        if let Some(used) = self.counter.give_up().await {
            let _ = events.send(used).await;
        }
        let _ = events.send(Event::Ended(end)).await;
    }

    fn read(&mut self, message: &Value) -> Vec<Event> {
        // What helpers of the agent say belongs to the tool that began them.
        if message["parent_tool_use_id"].is_string() {
            return Vec::new();
        }
        let kind = message["type"].as_str().unwrap_or_default();
        match (kind, message["subtype"].as_str().unwrap_or_default()) {
            ("system", "init") => {
                let mut events = Vec::new();
                let id = message["session_id"].as_str().unwrap_or_default();
                if !id.is_empty() && id != self.conversation {
                    self.conversation = id.to_owned();
                    events.push(Event::Known(id.to_owned()));
                }
                events.extend(self.sees_model(&message["model"]));
                self.is_over = self.is_replaced();
                if self.is_over {
                    let wanted = self.wanted.as_deref().unwrap_or_default();
                    let detail = format!("{wanted} → {}", self.works);
                    events.push(Event::Ended(End::failed("agent_model_refused", detail)));
                }
                events
            }
            // Without a status, not even an answer came.
            ("system", "api_retry")
                if message["error_status"].is_null()
                    && message["attempt"].as_u64() >= Some(TRIES) =>
            {
                self.is_over = true;
                vec![Event::Ended(End::failed("agent_unreachable", ""))]
            }
            ("assistant", _) => {
                self.refused |= message["error"] == "model_not_found";
                // Another one can take over while the chosen one is busy.
                let model = self.sees_model(&message["message"]["model"]);
                let said = blocks(message).filter_map(said);
                model.into_iter().chain(said).collect()
            }
            ("user", _) => blocks(message).filter_map(returned).collect(),
            ("result", subtype) => {
                let mut events = self.counter.count(&message["modelUsage"]);
                events.push(Event::Ended(self.ended(subtype, message)));
                events
            }
            _ => Vec::new(),
        }
    }

    /// Whether an organisation, say, does not allow the chosen model. Claude Code
    /// only warns, and takes another one.
    fn is_replaced(&self) -> bool {
        let wanted = self.wanted.as_deref();
        wanted.is_some_and(|wanted| was_replaced(wanted, &self.works))
    }

    fn sees_model(&mut self, model: &Value) -> Option<Event> {
        let model = model.as_str().unwrap_or_default();
        // What Claude Code says itself comes from "<synthetic>".
        if model.is_empty() || model.starts_with('<') || model == self.works {
            return None;
        }
        self.works = model.to_owned();
        Some(Event::Works(AgentModel {
            model: Some(self.works.clone()),
            effort: None,
        }))
    }

    fn ended(&mut self, subtype: &str, message: &Value) -> End {
        if std::mem::take(&mut self.stopping) {
            return End::Stopped;
        }
        if subtype == "success" && message["is_error"] != true {
            return End::Done;
        }
        let refused = std::mem::take(&mut self.refused);
        let code = match message["api_error_status"].as_u64() {
            _ if refused => "agent_model_refused",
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
    fn does_not_work_with_another_model_than_the_chosen_one() {
        let init = |model: &str| json!({ "type": "system", "subtype": "init", "session_id": "s", "model": model });
        let works = |model: &str| {
            Event::Works(AgentModel {
                model: Some(model.into()),
                effort: None,
            })
        };
        let mut run = Run::new(Counter::default(), Some("opus".into()));
        let events = run.read(&init("claude-opus-5-6"));
        assert_eq!(events, [Event::Known("s".into()), works("claude-opus-5-6")]);
        assert!(!run.is_over);
        // Another one takes over later, which is shown and goes on.
        let said = json!({ "type": "assistant", "message": { "model": "claude-sonnet-5-6", "content": [] } });
        assert_eq!(run.read(&said), [works("claude-sonnet-5-6")]);
        assert!(!run.is_over);

        let mut run = Run::new(Counter::default(), Some("opus".into()));
        let events = run.read(&init("claude-sonnet-5-6"));
        assert!(run.is_over);
        assert_eq!(
            events[2],
            Event::Ended(End::failed(
                "agent_model_refused",
                "opus → claude-sonnet-5-6"
            ))
        );
    }

    #[test]
    fn says_that_the_model_does_not_exist() {
        let mut run = Run::default();
        run.read(&json!({ "type": "assistant", "error": "model_not_found",
            "message": { "model": "<synthetic>", "content": [] } }));
        let end = json!({ "type": "result", "subtype": "success", "is_error": true, "result": "no such model" });
        assert_eq!(
            run.read(&end),
            [Event::Ended(End::failed(
                "agent_model_refused",
                "no such model"
            ))]
        );
    }

    #[test]
    fn counts_each_turn_once() {
        let mut run = Run::default();
        let result = |input: u64| {
            json!({ "type": "result", "subtype": "success", "is_error": false,
                "modelUsage": { "m": { "inputTokens": input, "outputTokens": 1 } } })
        };
        let input = |events: &[Event]| match &events[0] {
            Event::Used(used) => used.tokens.input,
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
