//! Claude Code speaks Messages itself. Parse the envelope and observe usage,
//! but never rebuild a message containing signed thinking blocks.

use super::{
    Bill, Connection, EngineError, Http, Protocol, Result, interrupted, invalid, malformed,
};
use crate::ai::sse::{data_of, event_end};
use owo_git_domain::usage::Tokens;
use reqwest::header::HeaderMap;
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};
use tokio::sync::mpsc::Sender;

pub(crate) type Output = Sender<Result<(bool, Vec<u8>)>>;
const MAX_REPLY: usize = 64 * 1024 * 1024;

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    model: &'a RawValue,
    #[serde(borrow)]
    fallbacks: Option<&'a RawValue>,
}

fn bind(body: &mut Vec<u8>, model: &str) -> Result<()> {
    // Deriving Deserialize rejects duplicate model fields. RawValue also
    // locates the one field that may need replacing, even with escaped keys.
    let fields: Envelope<'_> = serde_json::from_slice(body).map_err(|_| invalid("model"))?;
    if fields.fallbacks.is_some() {
        return Err(invalid("fallbacks"));
    }
    let raw = fields.model.get();
    let asked: String = serde_json::from_str(raw).map_err(|_| invalid("model"))?;
    if asked == model {
        return Ok(());
    }
    // Haiku is used in the background. Never let it pick a second model.
    if !asked.starts_with("claude-haiku-")
        && !asked.starts_with("claude-3-haiku-")
        && !asked.starts_with("claude-3-5-haiku-")
    {
        return Err(invalid("model"));
    }
    let start = raw.as_ptr() as usize - body.as_ptr() as usize;
    body.splice(start..start + raw.len(), json!(model).to_string().bytes());
    Ok(())
}

pub(crate) struct Request {
    http: Http,
    headers: HeaderMap,
    body: Vec<u8>,
    count: bool,
}

impl Request {
    pub(crate) fn new(
        target: &Connection,
        count: bool,
        headers: HeaderMap,
        mut body: Vec<u8>,
    ) -> Result<Self> {
        if target.spec.protocol != Protocol::Anthropic {
            return Err(EngineError::code("relay_protocol"));
        }
        bind(&mut body, &target.model)?;
        let base = target.base_url.trim_end_matches('/');
        let http = Http::new(base.strip_suffix("/v1").unwrap_or(base), target.key.clone())?;
        Ok(Self {
            http: http.anthropic(),
            headers,
            body,
            count,
        })
    }

    /// The return value is used only for the two project-free trial requests.
    pub(crate) async fn run(self, bill: &mut Bill, output: Option<&Output>) -> Result<Value> {
        let mut response = self
            .http
            .messages(self.count, &self.headers, self.body, bill)
            .await?;
        let streaming = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.starts_with("text/event-stream"));
        let mut remaining = MAX_REPLY;
        let mut buffer = Vec::new();
        let mut usage = Value::Null;
        let mut trial = Trial::default();
        while let Some(chunk) = response.chunk().await.map_err(|_| interrupted())? {
            remaining = remaining
                .checked_sub(chunk.len())
                .ok_or_else(|| EngineError::code("ai_reply_cut"))?;
            // The longest separator is four bytes. Do not rescan a large
            // unfinished event from the beginning with every network read.
            let mut scan = buffer.len().saturating_sub(3);
            buffer.extend_from_slice(&chunk);
            if !streaming {
                continue;
            }
            // Observe only whole events. In particular never forward an error
            // page that could echo request headers or part of the prompt.
            let mut start = 0;
            while let Some((length, gap)) = event_end(&buffer[scan..]) {
                scan += length + gap;
                let frame = &buffer[start..scan];
                start = scan;
                std::str::from_utf8(frame).map_err(|_| malformed())?;
                let mut finished = false;
                if let Some(data) = data_of(frame) {
                    let event = parse(data.as_bytes())?;
                    match event["type"].as_str() {
                        Some("message_start") => {
                            bill.model = actual_model(&event["message"]);
                            usage = event["message"]["usage"].clone();
                            if let Some(fields) = usage.as_object_mut() {
                                fields.remove("output_tokens");
                            }
                        }
                        Some("content_block_start") => bill.begin(),
                        Some("message_delta") => merge_usage(&mut usage, &event["usage"]),
                        Some("message_stop") => {
                            bill.tokens = tokens(&usage);
                            finished = true;
                        }
                        _ => {}
                    }
                    if output.is_none() {
                        trial.read(&event)?;
                    }
                }
                if let Some(send) = output {
                    write(send, true, frame.to_vec()).await?;
                }
                if finished {
                    return Ok(trial.reply);
                }
            }
            buffer.drain(..start);
        }
        if streaming {
            return Err(interrupted());
        }
        let reply = parse(&buffer)?;
        if !self.count {
            bill.model = actual_model(&reply);
            bill.tokens = tokens(&reply["usage"]);
        }
        if let Some(send) = output {
            write(send, false, buffer).await?;
        }
        Ok(reply)
    }
}

fn actual_model(message: &Value) -> Option<String> {
    message["model"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256 && !s.contains(char::is_control))
        .map(str::to_owned)
}

fn parse(data: &[u8]) -> Result<Value> {
    let v: Value = serde_json::from_slice(data).map_err(|_| malformed())?;
    if !v.is_object() {
        return Err(malformed());
    }
    if v["type"] == "error" || !v["error"].is_null() {
        return Err(EngineError::code("ai_unavailable"));
    }
    Ok(v)
}

async fn write(output: &Output, stream: bool, bytes: Vec<u8>) -> Result<()> {
    output
        .send(Ok((stream, bytes)))
        .await
        .map_err(|_| EngineError::code("cancelled"))
}

// Message deltas carry cumulative counters, not increments.
fn merge_usage(usage: &mut Value, more: &Value) {
    if let Some(fields) = more.as_object() {
        if !usage.is_object() {
            *usage = json!({});
        }
        for (key, value) in fields {
            usage[key] = value.clone();
        }
    }
}

fn tokens(usage: &Value) -> Option<Tokens> {
    let count = |key: &str| usage[key].as_u64().filter(|n| u32::try_from(*n).is_ok());
    let optional = |key: &str| {
        if usage[key].is_null() {
            Some(0)
        } else {
            count(key)
        }
    };
    Some(Tokens {
        input: count("input_tokens")?,
        output: count("output_tokens")?,
        cached: optional("cache_read_input_tokens")?,
        cache_write: optional("cache_creation_input_tokens")?,
    })
}

/// Only used for a probe. No user messages or project context are accumulated.
#[derive(Default)]
struct Trial {
    reply: Value,
    arguments: String,
}

impl Trial {
    fn read(&mut self, event: &Value) -> Result<()> {
        match event["type"].as_str() {
            Some("message_start") => self.reply = json!({"content":[]}),
            Some("content_block_start") => {
                self.arguments.clear();
                self.reply["content"]
                    .as_array_mut()
                    .ok_or_else(malformed)?
                    .push(event["content_block"].clone());
            }
            Some("content_block_delta" | "content_block_stop") => {
                let block = self.reply["content"]
                    .as_array_mut()
                    .and_then(|a| a.last_mut())
                    .ok_or_else(malformed)?;
                if !block.is_object() {
                    return Err(malformed());
                }
                if event["type"] == "content_block_stop" {
                    if !self.arguments.is_empty() {
                        block["input"] = serde_json::from_str(&self.arguments)
                            .map_err(|_| EngineError::code("relay_arguments"))?;
                    }
                } else {
                    let delta = &event["delta"];
                    if let Some(part) = delta["partial_json"].as_str() {
                        self.arguments.push_str(part);
                    }
                    for key in ["text", "thinking", "signature"] {
                        if let Some(part) = delta[key].as_str() {
                            if block[key].is_null() {
                                block[key] = Value::String(String::new());
                            }
                            let Value::String(text) = &mut block[key] else {
                                return Err(malformed());
                            };
                            text.push_str(part);
                        }
                    }
                }
            }
            Some("message_delta") => {
                self.reply["stop_reason"] = event["delta"]["stop_reason"].clone()
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    #[test]
    fn only_a_background_model_changes_and_only_its_value() {
        let original = br#"{ "messages":[{"model":"claude-haiku-4-5","signature":"\u0061\u0062"}], "mo\u0064el" : "claude-haiku-4-5" }"#;
        let mut bytes = original.to_vec();
        bind(&mut bytes, "claude-haiku-4-5").unwrap();
        assert_eq!(bytes, original);
        bind(&mut bytes, "claude-sonnet-5").unwrap();
        assert_eq!(bytes, br#"{ "messages":[{"model":"claude-haiku-4-5","signature":"\u0061\u0062"}], "mo\u0064el" : "claude-sonnet-5" }"#);
        for bad in [
            r#"{"model":"claude-opus-5"}"#,
            r#"{"model":"claude-sonnet-5","model":"claude-haiku-5-5"}"#,
            r#"{"model":"claude-sonnet-5","fallbacks":"default"}"#,
        ] {
            assert!(bind(&mut bad.as_bytes().to_vec(), "claude-sonnet-5").is_err());
        }
    }
}
