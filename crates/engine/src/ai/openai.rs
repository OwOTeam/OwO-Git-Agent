//! OpenAI through its Responses API, which OpenAI recommends for new projects.

use async_trait::async_trait;
use owo_git_domain::usage::Tokens;
use serde_json::{Value, json};

use super::http::{Http, plan_error, status_error};
use super::tools::read_input;
use super::{
    Bill, Call, Connection, Effort, LanguageModel, Progress, ProgressSender, Reply, Request,
    Speaker, not_empty, report,
};
use crate::error::{EngineError, Result};

pub struct OpenAi {
    http: Http,
    model: String,
    /// Paid by a plan of ChatGPT and not by a key.
    plan: bool,
}

impl OpenAi {
    pub fn new(connection: Connection) -> Result<Self> {
        Ok(OpenAi {
            http: Http::new(&connection.base_url, connection.key)?,
            plan: connection.spec.plan,
            model: connection.model,
        })
    }

    fn body(&self, request: &Request) -> Value {
        let mut input: Vec<Value> = request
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
        for round in &request.rounds {
            // Thoughts, calls and text in the order in which they came.
            input.extend(round.said.as_array().cloned().unwrap_or_default());
            input.extend(round.outcomes.iter().map(|outcome| {
                json!({ "type": "function_call_output", "call_id": outcome.id, "output": outcome.text })
            }));
        }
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
        if !request.tools.is_empty() {
            let tools = request.tools.iter().map(|tool| {
                json!({ "type": "function", "name": tool.name, "description": tool.about,
                    "parameters": tool.schema, "strict": false })
            });
            let tools: Vec<Value> = tools.collect();
            body["tools"] = if self.plan {
                // With a plan of ChatGPT, functions have to be in a group.
                json!([{ "type": "namespace", "name": "project",
                    "description": "Looks into the project of the user.", "tools": tools }])
            } else {
                tools.into()
            };
        }
        if let Some(schema) = &request.schema {
            body["text"] = json!({ "format": {
                "type": "json_schema", "name": "reply", "strict": true, "schema": schema
            }});
        }
        body
    }
}

fn call(item: &Value) -> Option<Call> {
    if item["type"] != "function_call" {
        return None;
    }
    Some(Call {
        id: item["call_id"].as_str()?.to_owned(),
        name: item["name"].as_str()?.to_owned(),
        input: read_input(item["arguments"].as_str().unwrap_or_default()),
    })
}

/// `input_tokens` includes what was read from the cache or written to it.
pub(super) fn tokens(usage: &Value) -> Option<Tokens> {
    let all = usage["input_tokens"].as_u64()?;
    let part = |name: &str| usage["input_tokens_details"][name].as_u64().unwrap_or(0);
    let (cached, cache_write) = (part("cached_tokens"), part("cache_write_tokens"));
    Some(Tokens {
        input: all.saturating_sub(cached.saturating_add(cache_write)),
        cached,
        cache_write,
        output: usage["output_tokens"].as_u64().unwrap_or(0),
    })
}

/// Older models refuse the `reasoning` field.
pub(super) fn thinks(model: &str) -> bool {
    !(model.starts_with("gpt-4") || model.starts_with("gpt-3") || model.starts_with("chatgpt"))
}

#[async_trait]
impl LanguageModel for OpenAi {
    async fn ask(
        &self,
        request: &Request,
        progress: &ProgressSender,
        bill: &mut Bill,
    ) -> Result<Reply> {
        let body = self.body(request);
        let mut stream = self.http.stream("/responses", &body, bill).await?;
        let mut reply = String::new();
        let mut refused = false;
        let mut items: Vec<Value> = Vec::new();
        report(progress, Progress::Thinking).await?;
        while let Some(event) = stream.next().await? {
            // Only the last event has it, whether the answer is complete or not.
            if let Some(tokens) = tokens(&event["response"]["usage"]) {
                bill.tokens = Some(tokens);
            }
            match event["type"].as_str().unwrap_or_default() {
                // Its thoughts are the first item, if there are any.
                "response.output_item.added" => bill.begin(),
                "response.output_text.delta" => {
                    bill.begin();
                    let text = event["delta"].as_str().unwrap_or_default().to_owned();
                    reply.push_str(&text);
                    report(progress, Progress::Text { text }).await?;
                }
                "response.output_item.done" => items.push(event["item"].clone()),
                "response.refusal.delta" | "response.refusal.done" => refused = true,
                "response.completed" if refused => return Err(EngineError::code("ai_refused")),
                "response.completed" => {
                    return not_empty(Reply {
                        calls: items.iter().filter_map(call).collect(),
                        said: items.into(),
                        text: reply,
                    });
                }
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
                    let error = &event["response"]["error"];
                    let code = error["code"].as_str().unwrap_or_default();
                    let message = error["message"].as_str().unwrap_or_default();
                    return Err(plan_error(code).unwrap_or_else(|| status_error(500, message)));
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
        if self.plan {
            // Another list, in the order OpenAI recommends.
            let list = self.http.read("/models").await?;
            let models = list["models"].as_array().into_iter().flatten();
            let shown = models.filter(|model| model["visibility"] == "list");
            let names = shown.filter_map(|model| model["slug"].as_str());
            return Ok(names.map(str::to_owned).collect());
        }
        self.http.models().await
    }
}
