//! Chat Completions: DeepSeek, Ollama and most other providers.

use async_trait::async_trait;
use owo_git_domain::usage::Tokens;
use serde_json::{Value, json};

use super::catalog::JsonSupport;
use super::http::{Http, status_error};
use super::{
    Bill, Connection, Effort, LanguageModel, Progress, ProgressSender, Request, Speaker, not_empty,
    report,
};
use crate::error::{EngineError, Result};

const PATH: &str = "/chat/completions";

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
        messages.extend(request.messages.iter().map(|message| {
            let role = match message.speaker {
                Speaker::User => "user",
                Speaker::Assistant => "assistant",
            };
            json!({ "role": role, "content": message.text })
        }));
        body["messages"] = messages.into();
        body
    }
}

/// `prompt_tokens` includes what came from the cache.
fn tokens(usage: &Value) -> Option<Tokens> {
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

#[async_trait]
impl LanguageModel for ChatCompletions {
    async fn ask(
        &self,
        request: &Request,
        progress: &ProgressSender,
        bill: &mut Bill,
    ) -> Result<String> {
        let mut body = self.body(request);
        let mut stream = match self.http.stream(PATH, &body).await {
            // Some services do not know the wish for the usage and refuse it.
            Err(error) if error.code == "ai_bad_request" => {
                body.as_object_mut()
                    .map(|body| body.remove("stream_options"));
                self.http.stream(PATH, &body).await?
            }
            answer => answer?,
        };
        bill.reached = true;
        let mut reply = String::new();
        let mut finish = String::new();
        let mut thinking = false;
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
            _ => not_empty(reply),
        }
    }

    async fn models(&self) -> Result<Vec<String>> {
        self.http.models().await
    }
}
