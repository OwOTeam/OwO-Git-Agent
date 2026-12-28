//! Chat Completions: DeepSeek, Ollama and most other providers.

use async_trait::async_trait;
use owo_git_domain::usage::Tokens;
use serde_json::{Value, json};

use super::catalog::JsonSupport;
use super::http::{Http, status_error};
use super::tools::read_input;
use super::{
    Bill, Call, Connection, Effort, LanguageModel, Message, Progress, ProgressSender, Reply,
    Request, Speaker, not_empty, report,
};
use crate::error::{EngineError, Result};

pub(super) const PATH: &str = "/chat/completions";

pub struct ChatCompletions {
    http: Http,
    connection: Connection,
}

impl ChatCompletions {
    pub fn new(connection: Connection) -> Result<Self> {
        Ok(ChatCompletions {
            http: Http::new(&connection.base_url, connection.key.clone())?,
            connection,
        })
    }

    fn body(&self, request: &Request) -> Value {
        let mut system = request.system.clone();
        let mut body = json!({
            "model": self.connection.model,
            "stream": true,
            "stream_options": { "include_usage": true },
        });
        if let Some(schema) = &request.schema {
            let support = self.connection.spec.json;
            if support == JsonSupport::Schema {
                body["response_format"] = json!({
                    "type": "json_schema",
                    "json_schema": { "name": "reply", "strict": true, "schema": schema }
                });
            } else {
                system.push_str(&format!(
                    "\nReply with one JSON object that matches this JSON schema, and nothing else:\n{schema}"
                ));
            }
            if support == JsonSupport::Object {
                body["response_format"] = json!({ "type": "json_object" });
            }
        }
        if let Some(effort) = effort(self.connection.spec.id, request.effort) {
            body["reasoning_effort"] = json!(effort);
        }
        let mut messages = vec![json!({ "role": "system", "content": system })];
        if !request.tools.is_empty() && self.wants_thoughts() {
            messages.push(json!({ "role": "user", "content": as_one(&request.messages) }));
        } else {
            messages.extend(request.messages.iter().map(|message| {
                let role = match message.speaker {
                    Speaker::User => "user",
                    Speaker::Assistant => "assistant",
                };
                json!({ "role": role, "content": message.text })
            }));
        }
        for round in &request.rounds {
            messages.push(round.said.clone());
            messages.extend(round.outcomes.iter().map(|outcome| {
                json!({ "role": "tool", "tool_call_id": outcome.id, "content": outcome.text })
            }));
        }
        body["messages"] = messages.into();
        if !request.tools.is_empty() {
            let tools = request.tools.iter().map(|tool| {
                json!({ "type": "function", "function": {
                    "name": tool.name, "description": tool.about, "parameters": tool.schema } })
            });
            body["tools"] = tools.collect();
        }
        body
    }

    /// DeepSeek wants its thoughts back with every answer as soon as there are
    /// tools, also for earlier questions, and refuses the request otherwise.
    fn wants_thoughts(&self) -> bool {
        self.connection.spec.id == "deepseek"
    }
}

/// Earlier questions and answers as one text. Their thoughts are not kept, so
/// they cannot be sent as answers of the model.
fn as_one(messages: &[Message]) -> String {
    let Some((question, earlier)) = messages.split_last() else {
        return String::new();
    };
    if earlier.is_empty() {
        return question.text.clone();
    }
    let lines = earlier.iter().map(|message| {
        let who = match message.speaker {
            Speaker::User => "User",
            Speaker::Assistant => "You",
        };
        format!("{who}: {}", message.text)
    });
    let earlier = lines.collect::<Vec<_>>().join("\n\n");
    format!(
        "<earlier_conversation>\n{earlier}\n</earlier_conversation>\n\n{}",
        question.text
    )
}

/// A call arrives in pieces, and several of them can be mixed.
#[derive(Debug, Default)]
pub(super) struct Pieces(pub(super) Vec<(String, String, String)>);

impl Pieces {
    pub(super) fn add(&mut self, delta: &Value) -> bool {
        let mut valid = true;
        for piece in delta.as_array().into_iter().flatten() {
            // Some servers leave the number out and send each call as a whole.
            let last = self.0.len().saturating_sub(1);
            let new_id = piece["id"].as_str().is_some_and(|id| !id.is_empty());
            let at = match piece["index"].as_u64() {
                Some(at) => at as usize,
                None if new_id => self.0.len(),
                None => last,
            };
            if at > 64 {
                valid = false;
                continue;
            }
            if self.0.len() <= at {
                self.0.resize_with(at + 1, Default::default);
            }
            let (id, name, input) = &mut self.0[at];
            let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
            if new_id {
                valid &= id.is_empty() || *id == piece["id"];
                *id = text(&piece["id"]);
            }
            name.push_str(&text(&piece["function"]["name"]));
            input.push_str(&text(&piece["function"]["arguments"]));
        }
        valid
    }

    fn calls(&self) -> Vec<Call> {
        let named = self.0.iter().filter(|(_, name, _)| !name.is_empty());
        named
            .map(|(id, name, input)| Call {
                id: id.clone(),
                name: name.clone(),
                input: read_input(input),
            })
            .collect()
    }

    /// What the model said, with everything that has to be sent back.
    fn said(&self, text: &str, thoughts: &str) -> Value {
        let calls = self.0.iter().filter(|(_, name, _)| !name.is_empty());
        let calls: Vec<Value> = calls
            .map(|(id, name, input)| {
                // Broken arguments would make the next request invalid.
                let input = if read_input(input).is_some() && !input.is_empty() {
                    input
                } else {
                    "{}"
                };
                json!({ "id": id, "type": "function",
                    "function": { "name": name, "arguments": input } })
            })
            .collect();
        let mut said = json!({ "role": "assistant", "content": text, "tool_calls": calls });
        if !thoughts.is_empty() {
            said["reasoning_content"] = json!(thoughts);
        }
        said
    }
}

/// `prompt_tokens` includes what came from the cache.
pub(super) fn tokens(usage: &Value) -> Option<Tokens> {
    let all = usage["prompt_tokens"].as_u64()?;
    let cached = usage["prompt_cache_hit_tokens"]
        .as_u64()
        .or_else(|| usage["prompt_tokens_details"]["cached_tokens"].as_u64())
        .unwrap_or(0);
    Some(Tokens {
        input: all.saturating_sub(cached),
        cached,
        cache_write: 0,
        output: usage["completion_tokens"].as_u64().unwrap_or(0),
    })
}

/// Only for providers that document the field; others may refuse it.
/// The first message often only says who is speaking.
fn says_something(delta: &Value) -> bool {
    let parts = ["content", "reasoning_content", "reasoning", "tool_calls"];
    parts.iter().any(|part| match &delta[part] {
        Value::String(text) => !text.is_empty(),
        Value::Array(calls) => !calls.is_empty(),
        _ => false,
    })
}

fn effort(provider: &str, effort: Effort) -> Option<&'static str> {
    match (provider, effort) {
        ("deepseek", Effort::Low) => Some("low"),
        ("deepseek", Effort::Medium | Effort::High) => Some("high"),
        // A model on this computer writes a few words per second, so thinking
        // takes minutes. Only a conflict is worth some of it.
        ("owo-ai-studio", Effort::Low | Effort::Medium) => Some("none"),
        ("owo-ai-studio", Effort::High) => Some("minimal"),
        _ => None,
    }
}

fn is_about_tools(error: &EngineError) -> bool {
    error.code == "ai_bad_request" && error.detail.to_lowercase().contains("tool")
}

#[async_trait]
impl LanguageModel for ChatCompletions {
    async fn ask(
        &self,
        request: &Request,
        progress: &ProgressSender,
        bill: &mut Bill,
    ) -> Result<Reply> {
        let mut body = self.body(request);
        let mut stream = match self.http.stream(PATH, &body, bill).await {
            // Many models on this computer cannot use tools. The snapshot is
            // still enough for an answer.
            Err(error) if is_about_tools(&error) && request.rounds.is_empty() => {
                body.as_object_mut().map(|body| body.remove("tools"));
                self.http.stream(PATH, &body, bill).await?
            }
            // Some services do not know the wish for the usage and refuse it.
            Err(error) if error.code == "ai_bad_request" => {
                body.as_object_mut()
                    .map(|body| body.remove("stream_options"));
                self.http.stream(PATH, &body, bill).await?
            }
            answer => answer?,
        };
        let mut reply = String::new();
        let mut finish = String::new();
        let mut thinking = false;
        let mut thoughts = String::new();
        let mut pieces = Pieces::default();
        while let Some(event) = stream.next().await? {
            if let Some(message) = event["error"]["message"].as_str() {
                return Err(status_error(500, message));
            }
            // Some send it with the last piece, others in one of its own.
            if let Some(tokens) = tokens(&event["usage"]) {
                bill.tokens = Some(tokens);
            }
            let choice = &event["choices"][0];
            if let Some(reason) = choice["finish_reason"].as_str() {
                finish = reason.to_owned();
            }
            pieces.add(&choice["delta"]["tool_calls"]);
            if says_something(&choice["delta"]) {
                bill.begin();
            }
            let thought = choice["delta"]["reasoning_content"].as_str();
            thoughts.push_str(thought.unwrap_or_default());
            let text = choice["delta"]["content"].as_str().unwrap_or_default();
            if !text.is_empty() {
                reply.push_str(text);
                let text = text.to_owned();
                report(progress, Progress::Text { text }).await?;
            } else if !thinking && reply.is_empty() {
                thinking = true;
                report(progress, Progress::Thinking).await?;
            }
        }
        match finish.as_str() {
            "length" => Err(EngineError::code("ai_reply_cut")),
            "content_filter" => Err(EngineError::code("ai_refused")),
            // The connection ended before the model did.
            "" | "aborted" | "insufficient_system_resource" => {
                Err(EngineError::new("ai_interrupted", finish))
            }
            _ => not_empty(Reply {
                calls: pieces.calls(),
                said: pieces.said(&reply, if self.wants_thoughts() { &thoughts } else { "" }),
                text: reply,
            }),
        }
    }

    async fn models(&self) -> Result<Vec<String>> {
        self.http.models().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_pieces_of_calls_together() {
        let mut pieces = Pieces::default();
        for delta in [
            json!([{ "index": 0, "id": "a", "function": { "name": "read", "arguments": "" } }]),
            json!([{ "index": 1, "id": "b", "function": { "name": "find", "arguments": "{\"x\"" } }]),
            json!([{ "index": 0, "function": { "arguments": "{\"path\":\"a.rs\"}" } }]),
            json!([{ "index": 1, "function": { "arguments": ":1" } }]),
            Value::Null,
        ] {
            pieces.add(&delta);
        }
        let calls = pieces.calls();
        assert_eq!(calls[0].input, Some(json!({ "path": "a.rs" })));
        // It was cut off, so it must not be carried out, nor sent back.
        assert_eq!((calls[1].name.as_str(), &calls[1].input), ("find", &None));
        let said = pieces.said("Hm", "thought");
        assert_eq!(said["tool_calls"][1]["function"]["arguments"], "{}");
        assert_eq!(said["reasoning_content"], "thought");
        // Whole calls without a number.
        let mut pieces = Pieces::default();
        for id in ["a", "b"] {
            pieces.add(&json!([{ "id": id, "function": { "name": id, "arguments": "{}" } }]));
        }
        assert_eq!(pieces.calls().len(), 2);
    }

    #[test]
    fn tells_an_earlier_conversation_in_one_message() {
        let message = |speaker, text: &str| Message {
            speaker,
            text: text.to_owned(),
        };
        let one = [message(Speaker::User, "Why?")];
        assert_eq!(as_one(&one), "Why?");
        let all = [
            message(Speaker::User, "Why?"),
            message(Speaker::Assistant, "So."),
            message(Speaker::User, "And?"),
        ];
        let text = as_one(&all);
        assert!(text.contains("User: Why?\n\nYou: So.") && text.ends_with("And?"));
    }
}
