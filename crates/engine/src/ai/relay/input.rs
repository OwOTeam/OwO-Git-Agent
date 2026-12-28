//! Both protocols start with the same checked, stateless history.

use super::{Thoughts, bad_call, invalid, valid_arguments};
use crate::ai::{Connection, Protocol, openai};
use crate::{EngineError, Result};
use serde_json::{Value, json};
use std::collections::HashSet;

pub(super) fn fields(source: &Value, names: &[&str]) -> Value {
    let mut result = json!({});
    for name in names {
        if let Some(value) = source.get(name) {
            result[name] = value.clone();
        }
    }
    result
}

fn required<'a>(item: &'a Value, field: &'static str) -> Result<&'a str> {
    item[field]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid(field))
}

fn content(value: &Value, chat: bool, field: &'static str) -> Result<Value> {
    if value.is_string() {
        return Ok(value.clone());
    }
    let mut blocks = Vec::new();
    let mut text = String::new();
    for block in value.as_array().ok_or_else(|| invalid(field))? {
        let (kind, part) = match block["type"].as_str() {
            Some(kind @ ("input_text" | "output_text")) => {
                (kind, block["text"].as_str().ok_or_else(|| invalid(field))?)
            }
            // There is no verified image capability in the provider catalog yet.
            Some("input_image" | "image_url") => ("input_text", "图片没有送出。"),
            _ => return Err(invalid(field)),
        };
        if chat {
            text.push_str(part)
        } else {
            blocks.push(json!({"type":kind,"text":part}));
        }
    }
    Ok(if chat {
        json!(text)
    } else {
        Value::Array(blocks)
    })
}

pub(super) fn prepare(
    connection: &Connection,
    request: &Value,
    thoughts: &mut Thoughts,
) -> Result<Value> {
    let chat = match connection.spec.protocol {
        Protocol::ChatCompletions => true,
        Protocol::OpenAiResponses => false,
        Protocol::Anthropic => return Err(EngineError::code("relay_protocol")),
    };
    for key in [
        "previous_response_id",
        "conversation",
        "context_management",
        "compact",
        "compaction",
        "remote_compaction",
        "prompt",
        "truncation",
    ] {
        if request.get(key).is_some() {
            return Err(invalid(key));
        }
    }
    for (field, expected) in [("store", false), ("stream", true)] {
        if request[field] != expected {
            return Err(invalid(field));
        }
    }
    if request.get("background").is_some_and(|v| v != false) {
        return Err(invalid("background"));
    }
    if !request["text"]["format"].is_null() && request["text"]["format"]["type"] != "text" {
        return Err(invalid("text.format"));
    }
    let mut body = json!({"model":connection.model,"stream":true,"parallel_tool_calls":false});
    let mut history = Vec::new();
    if let Some(value) = request.get("instructions") {
        let text = value.as_str().ok_or_else(|| invalid("instructions"))?;
        if chat {
            history.push(json!({"role":"system","content":text}))
        } else {
            body["instructions"] = json!(text)
        }
    }
    let mut names = HashSet::new();
    let mut tools = Vec::new();
    if let Some(all) = request.get("tools") {
        for tool in all.as_array().ok_or_else(|| invalid("tools"))? {
            if tool["type"] == "namespace" {
                continue;
            }
            if tool["type"] != "function"
                || !names.insert(required(tool, "name")?)
                || !tool["parameters"].is_object()
            {
                return Err(invalid("tools"));
            }
            let mut function = fields(tool, &["name", "description", "parameters", "strict"]);
            if chat {
                tools.push(json!({"type":"function","function":function}))
            } else {
                function["type"] = json!("function");
                tools.push(function)
            }
        }
    }
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        if let Some(choice) = request.get("tool_choice") {
            if !matches!(choice.as_str(), Some("auto" | "none" | "required")) {
                return Err(invalid("tool_choice"));
            }
            body["tool_choice"] = choice.clone();
        }
    }
    if let Some(limit) = request.get("max_output_tokens") {
        if limit.as_u64().unwrap_or_default() == 0 {
            return Err(invalid("max_output_tokens"));
        }
        body[if chat {
            "max_tokens"
        } else {
            "max_output_tokens"
        }] = limit.clone();
    }
    if chat {
        body["stream_options"] = json!({"include_usage":true});
        if connection.spec.id == "deepseek" {
            body["thinking"] = json!({"type":"disabled"});
        }
    } else {
        body["store"] = json!(false);
        if openai::thinks(&connection.model) {
            if let Some(reason) = request.get("reasoning") {
                body["reasoning"] = fields(reason, &["effort", "summary"]);
            }
            if request["include"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == "reasoning.encrypted_content"))
            {
                body["include"] = json!(["reasoning.encrypted_content"]);
            }
        }
    }

    let input = request["input"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| invalid("input"))?;
    let mut seen = HashSet::new();
    let mut pending = HashSet::new();
    let mut returning = false;
    for item in input {
        match item["type"].as_str().unwrap_or("message") {
            "message" => {
                if !pending.is_empty() {
                    return Err(bad_call());
                }
                let mut role = required(item, "role")?;
                if !matches!(role, "system" | "developer" | "user" | "assistant") {
                    return Err(invalid("role"));
                }
                if chat && role == "developer" {
                    role = "system"
                }
                let blocks = content(&item["content"], chat, "content")?;
                let mut message = json!({"role":role,"content":blocks});
                if !chat {
                    message["type"] = json!("message");
                    if role == "assistant"
                        && let Some(phase) = item["phase"].as_str()
                    {
                        message["phase"] = json!(phase)
                    }
                }
                history.push(message);
            }
            "reasoning" => {
                if !chat {
                    let mut reason = fields(item, &["type", "id", "encrypted_content"]);
                    reason["summary"] = item["summary"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|one| fields(one, &["type", "text"]))
                        .collect();
                    history.push(reason);
                }
            }
            "function_call" => {
                let id = required(item, "call_id")?;
                required(item, "name")?;
                let args = required(item, "arguments")?;
                valid_arguments(args)?;
                if returning && !pending.is_empty() || !seen.insert(id) {
                    return Err(bad_call());
                }
                returning = false;
                if chat {
                    if pending.is_empty() {
                        if history.last().is_none_or(|m| m["role"] != "assistant") {
                            history.push(json!({"role":"assistant","content":null}));
                        }
                        let message = history.last_mut().ok_or_else(bad_call)?;
                        message["tool_calls"] = json!([]);
                    }
                    let message = history.last_mut().ok_or_else(bad_call)?;
                    message["tool_calls"]
                        .as_array_mut()
                        .ok_or_else(bad_call)?
                        .push(super::thoughts::chat_call(item));
                } else {
                    history.push(fields(item, &["type", "name", "arguments", "call_id"]));
                }
                pending.insert(id);
            }
            "function_call_output" => {
                let id = required(item, "call_id")?;
                if !pending.remove(id) {
                    return Err(bad_call());
                }
                returning = true;
                let output = content(&item["output"], chat, "output")?;
                history.push(if chat {
                    json!({"role":"tool","tool_call_id":id,"content":output})
                } else {
                    json!({"type":"function_call_output","call_id":id,"output":output})
                });
            }
            "compaction" | "compaction_summary" => return Err(invalid("compaction")),
            _ => return Err(invalid("input.type")),
        }
    }
    if !pending.is_empty() {
        return Err(bad_call());
    }
    if chat {
        thoughts.replay(&mut history);
    }
    body[if chat { "messages" } else { "input" }] = Value::Array(history);
    Ok(body)
}
