//! OpenAI through its Responses API, which OpenAI recommends for new projects.

use async_trait::async_trait;
use owo_git_domain::usage::Tokens;
use serde_json::{Value, json};

use super::http::{Http, status_error};
use super::{
    Bill, Connection, Effort, LanguageModel, Progress, ProgressSender, Request, Speaker, not_empty,
    report,
};
use crate::error::{EngineError, Result};

pub struct OpenAi {
    http: Http,
    model: String,
}

impl OpenAi {
    pub fn new(connection: Connection) -> Result<Self> {
        Ok(OpenAi {
            http: Http::new(&connection.base_url, connection.key)?,
            model: connection.model,
        })
    }

    fn body(&self, request: &Request) -> Value {
        let input: Vec<Value> = request
            .messages
            .iter()
            .map(|message| {
                let role = match message.speaker {
                    Speaker::User => "user",
                    Speaker::Assistant => "assistant",
                };
                json!({ "role": role, "content": message.text })
            })
            .collect();
        let mut body = json!({
            "model": self.model,
            "instructions": request.system,
            "input": input,
            "stream": true,
            // Do not keep the conversation, which contains source code.
            "store": false,
        });
        if thinks(&self.model) {
            body["reasoning"] = json!({ "effort": match request.effort {
                Effort::Low => "low",
                Effort::Medium => "medium",
                Effort::High => "high",
            }});
        }
        if let Some(schema) = &request.schema {
            body["text"] = json!({ "format": {
                "type": "json_schema", "name": "reply", "strict": true, "schema": schema
            }});
        }
        body
    }
}

/// `input_tokens` includes what was read from the cache or written to it.
fn tokens(usage: &Value) -> Option<Tokens> {
    let all = usage["input_tokens"].as_u64()?;
    let part = |name: &str| usage["input_tokens_details"][name].as_u64().unwrap_or(0);
    let (cached, cache_write) = (part("cached_tokens"), part("cache_write_tokens"));
    Some(Tokens {
        input: all.saturating_sub(cached + cache_write),
        cached,
        cache_write,
        output: usage["output_tokens"].as_u64().unwrap_or(0),
    })
}

/// Older models refuse the `reasoning` field.
fn thinks(model: &str) -> bool {
    !(model.starts_with("gpt-4") || model.starts_with("gpt-3") || model.starts_with("chatgpt"))
}

#[async_trait]
impl LanguageModel for OpenAi {
    async fn ask(
        &self,
        request: &Request,
        progress: &ProgressSender,
        bill: &mut Bill,
    ) -> Result<String> {
        let mut stream = self.http.stream("/responses", &self.body(request)).await?;
        let mut reply = String::new();
        let mut refused = false;
        bill.reached = true;
        report(progress, Progress::Thinking).await?;
        while let Some(event) = stream.next().await? {
            // Only the last event has it, whether the answer is complete or not.
            if let Some(tokens) = tokens(&event["response"]["usage"]) {
                bill.tokens = Some(tokens);
            }
            match event["type"].as_str().unwrap_or_default() {
                "response.output_text.delta" => {
                    let text = event["delta"].as_str().unwrap_or_default().to_owned();
                    reply.push_str(&text);
                    report(progress, Progress::Text { text }).await?;
                }
                "response.refusal.delta" | "response.refusal.done" => refused = true,
                "response.completed" if refused => return Err(EngineError::code("ai_refused")),
                "response.completed" => return not_empty(reply),
                "response.incomplete" => {
                    let reason = event["response"]["incomplete_details"]["reason"]
                        .as_str()
                        .unwrap_or_default();
                    let code = if reason == "content_filter" {
                        "ai_refused"
                    } else {
                        "ai_reply_cut"
                    };
                    return Err(EngineError::new(code, reason));
                }
                "response.failed" => {
                    let message = &event["response"]["error"]["message"];
                    return Err(status_error(500, message.as_str().unwrap_or_default()));
                }
                "error" => {
                    let message = event["message"].as_str();
                    return Err(status_error(500, message.unwrap_or_default()));
                }
                _ => {}
            }
        }
        Err(EngineError::code("ai_interrupted"))
    }

    async fn models(&self) -> Result<Vec<String>> {
        self.http.models().await
    }
}
