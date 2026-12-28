//! An HTTP Responses conversation, with no server-side history. Only the
//! workspace can open a connection, after checking the ticket and starting a bill.

mod chat;
mod context;
pub use context::Context;
pub(crate) use context::Location;
mod input;
pub(crate) mod messages;
mod native;
mod thoughts;

use super::{
    Bill, Connection, Protocol,
    http::{EventStream, Http},
    tools::read_input,
};
use crate::{EngineError, Result, keyed};
use owo_git_domain::codes;
use serde_json::{Value, json};
use std::collections::HashSet;
use tokio::sync::mpsc::Sender;

pub(crate) use thoughts::Thoughts;
pub(crate) type Output = Sender<Result<Value>>;

fn invalid(field: &'static str) -> EngineError {
    EngineError::new("bad_request", field)
}
fn bad_call() -> EngineError {
    EngineError::code("relay_call")
}
fn malformed() -> EngineError {
    EngineError::code("ai_bad_reply")
}
fn interrupted() -> EngineError {
    EngineError::code("ai_interrupted")
}

fn valid_arguments(text: &str) -> Result<()> {
    if text.trim().is_empty() || read_input(text).is_none() {
        return Err(EngineError::code("relay_arguments"));
    }
    Ok(())
}

pub(crate) struct Request {
    client: Http,
    chat: bool,
    body: Value,
    names: HashSet<String>,
    previous: HashSet<String>,
}

impl Request {
    pub(crate) fn new(
        connection: &Connection,
        request: &Value,
        thoughts: &mut Thoughts,
    ) -> Result<Self> {
        let body = input::prepare(connection, request, thoughts)?;
        let names = request["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["type"] == "function")
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect();
        let previous = request["input"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["type"] == "function_call")
            .filter_map(|v| v["call_id"].as_str().map(str::to_owned))
            .collect();
        Ok(Self {
            client: Http::new(&connection.base_url, connection.key.clone())?,
            chat: connection.spec.protocol == Protocol::ChatCompletions,
            body,
            names,
            previous,
        })
    }

    pub(crate) async fn run(
        self,
        bill: &mut Bill,
        thoughts: &mut Thoughts,
        send: Option<&Output>,
    ) -> Result<Vec<Value>> {
        let path = if self.chat {
            super::chat::PATH
        } else {
            "/responses"
        };
        let id = keyed::new_key()?;
        // If cancelled while waiting for headers we cannot know the cost.
        bill.reached = true;
        let mut stream = self.client.relay(path, &self.body, bill).await?;
        let mut events = Events {
            send,
            sequence: 0,
            id,
            names: self.names,
            seen: self.previous,
            reasoning: None,
        };
        events
            .emit(
                "response.created",
                json!({"response":{"id":events.id,"status":"in_progress"}}),
            )
            .await?;
        let answer = if self.chat {
            chat::read(&mut stream, bill, thoughts, &mut events).await
        } else {
            native::read(&mut stream, bill, &mut events).await
        };
        match answer {
            Ok(output) => {
                let usage = bill.tokens.map(|tokens| {
                    let input = tokens.input + tokens.cached + tokens.cache_write;
                    let mut usage = json!({
                        "input_tokens": input,
                        "output_tokens": tokens.output,
                        "total_tokens": input + tokens.output,
                        "input_tokens_details": {
                            "cached_tokens": tokens.cached,
                            "cache_write_tokens": tokens.cache_write
                        }
                    });
                    if let Some(reasoning) = events.reasoning {
                        usage["output_tokens_details"] = json!({"reasoning_tokens":reasoning});
                    }
                    usage
                });
                let response =
                    json!({"id":events.id,"status":"completed","output":output,"usage":usage});
                events
                    .emit("response.completed", json!({"response":response}))
                    .await?;
                Ok(output)
            }
            Err(error) => {
                let code = codes::find(error.code);
                events
                    .emit(
                        "response.failed",
                        json!({"response":{"id":events.id,"status":"failed",
                    "error":{"code":code.name,"message":code.message}}}),
                    )
                    .await?;
                Err(EngineError::code(code.name))
            }
        }
    }
}

struct Events<'a> {
    send: Option<&'a Output>,
    id: String,
    sequence: u64,
    names: HashSet<String>,
    seen: HashSet<String>,
    reasoning: Option<u64>,
}

impl Events<'_> {
    // Treat impossible counters as unknown, before pricing or summing them.
    fn usage(&mut self, bill: &mut Bill, tokens: owo_git_domain::usage::Tokens, detail: &Value) {
        if [
            tokens.input,
            tokens.cached,
            tokens.cache_write,
            tokens.output,
        ]
        .iter()
        .all(|n| u32::try_from(*n).is_ok())
        {
            bill.tokens = Some(tokens);
            self.reasoning = detail["reasoning_tokens"]
                .as_u64()
                .filter(|n| *n <= tokens.output);
        }
    }

    async fn emit(&mut self, kind: &str, mut event: Value) -> Result<()> {
        event["type"] = json!(kind);
        event["sequence_number"] = json!(self.sequence);
        self.sequence += 1;
        if let Some(send) = self.send {
            send.send(Ok(event))
                .await
                .map_err(|_| EngineError::code("cancelled"))?;
        }
        Ok(())
    }

    fn check(&mut self, item: &Value) -> Result<()> {
        let id = item["call_id"].as_str().ok_or_else(bad_call)?;
        let name = item["name"].as_str().ok_or_else(bad_call)?;
        if id.is_empty() || !self.names.contains(name) || !self.seen.insert(id.to_owned()) {
            return Err(bad_call());
        }
        valid_arguments(item["arguments"].as_str().unwrap_or_default())
    }

    async fn call(&mut self, index: usize, item: &Value) -> Result<()> {
        let mut start = item.clone();
        start["arguments"] = json!("");
        start["status"] = json!("in_progress");
        self.emit(
            "response.output_item.added",
            json!({"output_index":index,"item":start}),
        )
        .await?;
        self.emit(
            "response.function_call_arguments.delta",
            json!({"output_index":index,"item_id":item["id"],"delta":item["arguments"]}),
        )
        .await?;
        self.emit("response.function_call_arguments.done",json!({"output_index":index,"item_id":item["id"],"arguments":item["arguments"],"name":item["name"]})).await?;
        self.emit(
            "response.output_item.done",
            json!({"output_index":index,"item":item}),
        )
        .await
    }
}

async fn next(stream: &mut EventStream) -> Result<Option<Value>> {
    let data = stream
        .data()
        .await
        .map_err(|error| match error.code {
            "ai_reply_cut" | "ai_bad_reply" | "ai_timeout" => EngineError::code(error.code),
            _ => interrupted(),
        })?
        .ok_or_else(interrupted)?;
    if data.trim() == "[DONE]" {
        return Ok(None);
    }
    let value: Value = serde_json::from_str(&data).map_err(|_| malformed())?;
    if !value.is_object() || !value["error"].is_null() {
        return Err(malformed());
    }
    Ok(Some(value))
}
