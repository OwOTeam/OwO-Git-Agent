//! Follows one turn after the other, and carries the orders to Claude Code.

use std::{collections::HashSet, time::Duration};

use owo_git_domain::agent_model::{AgentModel, was_replaced};
use owo_git_domain::task::Outcome;
use owo_git_domain::task::command::{CommandOutput, runs};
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
/// How long the first words of a turn wait for what was used before it.
const BEFORE_TIMEOUT: Duration = Duration::from_secs(10);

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
    /// Claude Code has to say first where its numbers begin.
    is_asking: bool,
    /// What the user has said meanwhile.
    held: Option<String>,
    counter: Counter,
    commands: HashSet<String>,
    routed: bool,
    initialized: bool,
}

impl Run {
    /// `resumes`: an earlier conversation goes on.
    pub fn new(counter: Counter, wanted: Option<String>, resumes: bool) -> Self {
        Run {
            counter,
            wanted,
            is_asking: resumes,
            ..Run::default()
        }
    }

    pub fn routed(wanted: Option<String>) -> Self {
        Run {
            wanted,
            routed: true,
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
        let mut patience = Box::pin(tokio::time::sleep(BEFORE_TIMEOUT));
        if self.is_asking {
            // If it fails, the process has ended, and `next` says why.
            let _ = talking.send(&self.counter.question()).await;
        }
        loop {
            tokio::select! {
                order = orders.recv() => {
                    let message = match order {
                        // Nobody holds the session any more.
                        None => return,
                        // What it hears now would already be in its numbers.
                        Some(Order::Say(text)) if self.is_asking => {
                            self.held = Some(text);
                            continue;
                        }
                        // It has not heard anything yet.
                        Some(Order::Stop) if self.routed => {
                            let _ = events.send(Event::Ended(End::Stopped)).await;
                            return;
                        }
                        Some(Order::Stop) if self.is_asking => {
                            self.give_up(&events, End::Stopped).await;
                            return;
                        }
                        Some(Order::Say(text)) => {
                            self.stopping = false;
                            words(&text)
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
                () = &mut patience, if self.is_asking => {
                    tracing::warn!("Claude Code did not say what was used before");
                    self.begin(&mut talking).await;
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
                    if self.is_asking && self.counter.begins_at(&message) {
                        self.begin(&mut talking).await;
                    }
                    if !self.routed {
                        self.counter.see_who_pays(&message).await;
                    }
                    let found = self.read(&message);
                    for event in found {
                        if self.routed && let Event::Ended(end) = event {
                            let _ = events.send(Event::Ended(end.without_details())).await;
                            return;
                        }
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

    /// Claude Code may hear now what the user has said.
    async fn begin(&mut self, talking: &mut Talking) {
        self.is_asking = false;
        if let Some(text) = self.held.take() {
            let _ = talking.send(&words(&text)).await;
        }
    }

    /// Ends a turn that Claude Code itself did not end.
    async fn give_up(&mut self, events: &mpsc::Sender<Event>, end: End) {
        if !self.routed
            && let Some(used) = self.counter.give_up().await
        {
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
        if self.routed && !self.initialized && matches!(kind, "assistant" | "user" | "result") {
            self.is_over = true;
            return vec![Event::Ended(End::failed("agent_failed", ""))];
        }
        match (kind, message["subtype"].as_str().unwrap_or_default()) {
            ("system", "init") if self.routed && message["permissionMode"] != "default" => {
                self.is_over = true;
                vec![Event::Ended(End::failed("agent_failed", ""))]
            }
            ("system", "init") => {
                self.initialized = true;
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
                let said = blocks(message).filter_map(said).inspect(|event| {
                    if let Event::Tool { id, name, .. } = event
                        && runs(name)
                    {
                        self.commands.insert(id.clone());
                    }
                });
                model.into_iter().chain(said).collect()
            }
            ("user", _) => blocks(message)
                .filter_map(|block| returned(block, &mut self.commands))
                .collect(),
            ("result", subtype) => {
                self.commands.clear();
                let mut events = if self.routed {
                    Vec::new()
                } else {
                    self.counter.count(&message["modelUsage"])
                };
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

/// Of the user.
pub(super) fn words(text: &str) -> Value {
    json!({ "type": "user", "message": { "role": "user", "content": text } })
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
                display: None,
            })
        }
        _ => None,
    }
}

fn returned(block: &Value, commands: &mut HashSet<String>) -> Option<Event> {
    if block["type"] != "tool_result" {
        return None;
    }
    let id = block["tool_use_id"].as_str()?.to_owned();
    let failed = block["is_error"] == true;
    let outcome = if failed {
        Outcome::Failed
    } else {
        Outcome::Done
    };
    let command = commands.remove(&id);
    // The stream carries one merged result. A successful command may have
    // written to stderr, but this content does not tell us that it did.
    let output = if command && failed {
        let content = &block["content"];
        match content.as_str() {
            Some(text) => CommandOutput::failed(text),
            None => {
                let text = content
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|part| part["type"] == "text")
                    .filter_map(|part| part["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                CommandOutput::failed(&text)
            }
        }
    } else {
        None
    };
    Some(Event::ToolEnded {
        id,
        outcome,
        output,
    })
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
mod tests;
