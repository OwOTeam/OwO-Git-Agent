//! Follows one turn after the other, and carries the orders to Codex.

use std::collections::HashMap;
use std::time::Duration;

use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::task::command;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::super::{End, Event, Order};
use super::Server;
use super::count::Counter;
use super::limits::{credits, text, windows};
use super::reading::{completed_tool, describe, ended};
use crate::error::Result;

/// After this, a turn that does not stop is ended with its process.
const STOP_TIMEOUT: Duration = Duration::from_secs(8);

/// A question of Codex that waits for the user.
struct Waiting {
    id: Value,
    method: String,
}

#[derive(Default)]
pub struct Run {
    thread: String,
    counter: Counter,
    routed: bool,
    /// The model it works with, and how hard that thinks.
    works: AgentModel,
    turn: Option<String>,
    /// The user has ended the turn, maybe before Codex gave it a name.
    stopping: bool,
    /// Paths of changes, which a request for permission does not repeat.
    changes: HashMap<String, String>,
    waiting: HashMap<String, Waiting>,
}

impl Run {
    pub fn new(thread: &str, counter: Counter, works: AgentModel, routed: bool) -> Self {
        Run {
            thread: thread.to_owned(),
            counter,
            routed,
            works,
            ..Run::default()
        }
    }

    pub async fn run(
        mut self,
        mut server: Server,
        mut orders: mpsc::Receiver<Order>,
        events: mpsc::Sender<Event>,
    ) {
        let _ = events.send(Event::Known(self.thread.clone())).await;
        let _ = events.send(Event::Works(self.works.clone())).await;
        let never = Duration::from_secs(u64::from(u32::MAX));
        let mut deadline = Box::pin(tokio::time::sleep(never));
        loop {
            tokio::select! {
                () = &mut deadline => {
                    // The process ends with this function. `resume` goes on.
                    let _ = events.send(Event::Ended(End::Stopped)).await;
                    return;
                }
                order = orders.recv() => {
                    // Nobody holds the session any more.
                    let Some(order) = order else { return };
                    if self.routed && order == Order::Stop {
                        let _ = events.send(Event::Ended(End::Stopped)).await;
                        return;
                    }
                    if order == Order::Stop {
                        deadline = Box::pin(tokio::time::sleep(STOP_TIMEOUT));
                    }
                    if let Err(error) = self.obey(&mut server, order).await {
                        let _ = events.send(Event::Ended(End::failed(error.code, error.detail))).await;
                        return;
                    }
                }
                message = server.talking.next() => {
                    let Some(message) = message else {
                        let words = server.talking.last_words().await;
                        let _ = events.send(Event::Ended(End::failed("agent_failed", words))).await;
                        return;
                    };
                    let (found, answer) = self.read(&message);
                    if let Some(answer) = answer {
                        let _ = server.send(&answer).await;
                    }
                    for event in found {
                        if self.routed && let Event::Ended(end) = event {
                            let _ = events.send(Event::Ended(end.without_details())).await;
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

    async fn obey(&mut self, server: &mut Server, order: Order) -> Result<()> {
        match order {
            Order::Say(text) => {
                let input = json!([{ "type": "text", "text": text }]);
                let params = json!({ "threadId": self.thread, "input": input });
                server.ask("turn/start", params).await?;
            }
            Order::Answer { id, allow } => {
                if let Some(waiting) = self.waiting.remove(&id) {
                    server.send(&answer(&waiting, allow)).await?;
                }
            }
            Order::Stop => {
                self.stopping = true;
                if let Some(turn) = &self.turn {
                    server.send(&self.interrupt(turn)).await?;
                }
            }
        }
        Ok(())
    }

    fn interrupt(&self, turn: &str) -> Value {
        let params = json!({ "threadId": self.thread, "turnId": turn });
        json!({ "id": "stop", "method": "turn/interrupt", "params": params })
    }

    /// What a message means, and what to answer at once.
    fn read(&mut self, message: &Value) -> (Vec<Event>, Option<Value>) {
        let Some(method) = message["method"].as_str() else {
            // The answer to one of our own requests, such as `turn/start`. The
            // turn may have ended by itself before it could be stopped.
            if message["id"] == "stop" {
                return (Vec::new(), None);
            }
            let failed = message["error"]["message"].as_str();
            let end = failed.map(|error| Event::Ended(End::failed("agent_failed", error)));
            return (end.into_iter().collect(), None);
        };
        let params = &message["params"];
        if !message["id"].is_null() {
            return self.asked(method, &message["id"], params);
        }
        let found = self.told(method, params);
        let late = method == "turn/started" && self.stopping;
        let turn = self.turn.as_ref().filter(|_| late);
        (found, turn.map(|turn| self.interrupt(turn)))
    }

    fn told(&mut self, method: &str, params: &Value) -> Vec<Event> {
        let item = &params["item"];
        match method {
            "turn/started" => {
                self.turn = params["turn"]["id"].as_str().map(str::to_owned);
                Vec::new()
            }
            "item/started" => {
                let Some((name, about)) = describe(item) else {
                    return Vec::new();
                };
                let id = text(&item["id"]);
                if item["type"] == "fileChange" {
                    self.changes.insert(id.clone(), about.clone());
                }
                let display = (item["type"] == "commandExecution")
                    .then(|| command::restore(&about))
                    .flatten();
                vec![Event::Tool {
                    id,
                    name,
                    about,
                    display,
                }]
            }
            "item/completed" => match item["type"].as_str() {
                Some("agentMessage" | "plan") => {
                    let said = text(&item["text"]);
                    let empty = said.trim().is_empty();
                    (!empty).then_some(Event::Text(said)).into_iter().collect()
                }
                _ => completed_tool(item, self.routed).into_iter().collect(),
            },
            "account/rateLimits/updated" | "thread/tokenUsage/updated" if self.routed => Vec::new(),
            "model/rerouted" if self.routed => {
                vec![Event::Ended(End::failed("agent_model_refused", ""))]
            }
            "thread/tokenUsage/updated" | "model/rerouted" => {
                let used = self.counter.count(params).map(Event::Used);
                used.into_iter().chain(self.rerouted(params)).collect()
            }
            "account/rateLimits/updated" => {
                let limits = &params["rateLimits"];
                self.counter.see_limits(limits);
                let windows = windows(limits);
                let told = limits["credits"].is_object();
                let credits = told.then(|| credits(limits));
                let limits = Event::Limits { windows, credits };
                let said = !matches!(&limits, Event::Limits { windows, .. } if windows.is_empty());
                said.then_some(limits).into_iter().collect()
            }
            "turn/completed" => {
                self.turn = None;
                self.stopping = false;
                self.waiting.clear();
                vec![Event::Ended(ended(
                    &params["turn"],
                    self.works.model.as_deref(),
                ))]
            }
            _ => Vec::new(),
        }
    }

    /// OpenAI has another model answer, for reasons of its own.
    fn rerouted(&mut self, params: &Value) -> Option<Event> {
        let model = params["toModel"].as_str()?;
        if params["threadId"] != *self.thread {
            return None;
        }
        self.works.model = Some(model.to_owned());
        Some(Event::Works(self.works.clone()))
    }

    fn asked(&mut self, method: &str, id: &Value, params: &Value) -> (Vec<Event>, Option<Value>) {
        let reason = params["reason"].as_str().unwrap_or_default();
        let (name, about) = match method {
            "item/commandExecution/requestApproval" => {
                let command = params["command"].as_str().unwrap_or(reason);
                ("command".to_owned(), command.to_owned())
            }
            "item/fileChange/requestApproval" => {
                let item = params["itemId"].as_str().unwrap_or_default();
                let paths = self.changes.get(item).cloned();
                (
                    "edit".to_owned(),
                    paths.unwrap_or_else(|| reason.to_owned()),
                )
            }
            // A form would need a window of its own. A plain yes or no is how
            // Codex asks before it uses a tool of another server.
            "mcpServer/elicitation/request" if is_yes_or_no(params) => {
                let server = params["serverName"].as_str().unwrap_or("mcp");
                (server.to_owned(), text(&params["message"]))
            }
            _ => {
                let error = json!({ "code": -32601, "message": "not supported" });
                return (Vec::new(), Some(json!({ "id": id, "error": error })));
            }
        };
        let key = id.to_string();
        let waiting = Waiting {
            id: id.clone(),
            method: method.to_owned(),
        };
        self.waiting.insert(key.clone(), waiting);
        // Not shortened: whoever decides has to see all of it.
        let about = about.trim().to_owned();
        let display = if method == "item/commandExecution/requestApproval" {
            params["command"].as_str().and_then(command::restore)
        } else {
            None
        };
        (
            vec![Event::Asks {
                id: key,
                name,
                about,
                display,
            }],
            None,
        )
    }
}

fn is_yes_or_no(params: &Value) -> bool {
    let fields = params["requestedSchema"]["properties"].as_object();
    params["url"].is_null() && fields.is_none_or(serde_json::Map::is_empty)
}

fn answer(waiting: &Waiting, allow: bool) -> Value {
    let word = if allow { "accept" } else { "decline" };
    let result = if waiting.method == "mcpServer/elicitation/request" {
        json!({ "action": word, "content": {} })
    } else {
        json!({ "decision": word })
    };
    json!({ "id": waiting.id, "result": result })
}

#[cfg(test)]
mod tests;
