//! Native Responses. Keep native reasoning and text, but hold the entire
//! batch of calls until the provider confirms successful completion.

use super::{
    Bill, EventStream, Events, bad_call, input::fields, interrupted, malformed, next,
    valid_arguments,
};
use crate::ai::openai::tokens;
use crate::{EngineError, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Default)]
struct Item {
    start: Option<Value>,
    arguments: String,
    done: Option<Value>,
    sent: bool,
}

fn clean(item: &Value) -> Result<Value> {
    if item["status"] == "incomplete" || item["status"] == "failed" {
        return Err(interrupted());
    }
    let mut result = fields(item, &["type", "id", "status"]);
    match item["type"].as_str() {
        Some("function_call") => {
            result = fields(
                item,
                &["type", "id", "status", "call_id", "arguments", "name"],
            );
        }
        Some("message") => {
            if item["role"] != "assistant" {
                return Err(malformed());
            }
            result["role"] = json!("assistant");
            if let Some(phase) = item["phase"].as_str() {
                result["phase"] = json!(phase)
            }
            let mut parts = Vec::new();
            for part in item["content"].as_array().ok_or_else(malformed)? {
                if part["type"] == "refusal" {
                    return Err(EngineError::code("ai_refused"));
                }
                if part["type"] != "output_text" || !part["text"].is_string() {
                    return Err(malformed());
                }
                parts.push(json!({"type":"output_text","text":part["text"],"annotations":[]}));
            }
            result["content"] = Value::Array(parts);
        }
        Some("reasoning") => {
            result["summary"] = item["summary"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|one| fields(one, &["type", "text"]))
                .collect();
            if let Some(encrypted) = item["encrypted_content"].as_str() {
                result["encrypted_content"] = json!(encrypted)
            }
        }
        _ => return Err(malformed()),
    }
    Ok(result)
}

impl Item {
    fn finish(&mut self, raw: &Value) -> Result<()> {
        if raw.get("status").is_some_and(|s| s != "completed") {
            return Err(interrupted());
        }
        let item = clean(raw)?;
        if let Some(start) = &self.start {
            for key in ["type", "id", "name", "call_id"] {
                if !start[key].is_null() && start[key] != item[key] {
                    return Err(bad_call());
                }
            }
        }
        if item["type"] == "function_call" {
            let args = item["arguments"].as_str().unwrap_or_default();
            valid_arguments(args)?;
            if !self.arguments.is_empty() && self.arguments != args {
                return Err(bad_call());
            }
        }
        if let Some(done) = &self.done
            && *done != item
        {
            return Err(malformed());
        }
        self.done = Some(item);
        Ok(())
    }
}

pub(super) async fn read(
    stream: &mut EventStream,
    bill: &mut Bill,
    events: &mut Events<'_>,
) -> Result<Vec<Value>> {
    let mut items = BTreeMap::<u64, Item>::new();
    let mut holding = false;
    while let Some(event) = next(stream).await? {
        let kind = event["type"].as_str().ok_or_else(malformed)?;
        let response = &event["response"];
        if let Some(model) = response["model"].as_str().filter(|s| !s.is_empty()) {
            bill.model = Some(model.to_owned());
        }
        if response["usage"]["output_tokens"].is_u64()
            && let Some(tokens) = tokens(&response["usage"])
        {
            events.usage(bill, tokens, &response["usage"]["output_tokens_details"]);
        }
        match kind {
            "response.created" | "response.in_progress" | "response.queued" => continue,
            "response.incomplete" => return Err(EngineError::code("ai_reply_cut")),
            "response.failed" | "error" => return Err(interrupted()),
            "response.completed" => {
                if !response.is_object()
                    || response.get("status").is_some_and(|s| s != "completed")
                    || !response["error"].is_null()
                {
                    return Err(interrupted());
                }
                if let Some(all) = response.get("output") {
                    let all = all.as_array().ok_or_else(malformed)?;
                    if all.len() != items.len() {
                        return Err(interrupted());
                    }
                    for (at, raw) in all.iter().enumerate() {
                        let item = items.get_mut(&(at as u64)).ok_or_else(interrupted)?;
                        if item.done.is_none() {
                            return Err(interrupted());
                        }
                        item.finish(raw)?;
                    }
                }
                return publish(items, events).await;
            }
            _ => {}
        }
        let index = event["output_index"].as_u64().ok_or_else(malformed)?;
        let item = items.entry(index).or_default();
        if let Some(start) = &item.start
            && let Some(id) = event.get("item_id")
            && !start["id"].is_null()
            && start["id"] != *id
        {
            return Err(bad_call());
        }
        if item.done.is_some() {
            return Err(malformed());
        }
        bill.begin();
        let mut data = fields(
            &event,
            &[
                "output_index",
                "content_index",
                "summary_index",
                "item_id",
                "delta",
                "text",
            ],
        );
        match kind {
            "response.output_item.added" => {
                let start = clean(&event["item"])?;
                holding |= start["type"] == "function_call";
                data["item"] = start.clone();
                if item.start.replace(start).is_some() {
                    return Err(malformed());
                }
            }
            "response.output_item.done" => {
                item.finish(&event["item"])?;
                holding |= event["item"]["type"] == "function_call";
                data["item"] = json!(item.done);
                item.sent = !holding;
            }
            "response.function_call_arguments.delta" => {
                holding = true;
                item.arguments
                    .push_str(event["delta"].as_str().ok_or_else(bad_call)?);
            }
            "response.function_call_arguments.done" => {
                holding = true;
                let args = event["arguments"].as_str().ok_or_else(bad_call)?;
                valid_arguments(args)?;
                if !item.arguments.is_empty() && item.arguments != args {
                    return Err(bad_call());
                }
                item.arguments = args.to_owned();
            }
            "response.content_part.added"
            | "response.content_part.done"
            | "response.reasoning_summary_part.added"
            | "response.reasoning_summary_part.done" => {
                data["part"] = fields(&event["part"], &["type", "text"]);
            }
            "response.output_text.delta"
            | "response.output_text.done"
            | "response.reasoning_summary_text.delta"
            | "response.reasoning_summary_text.done"
            | "response.reasoning_text.delta"
            | "response.reasoning_text.done" => {}
            "response.refusal.delta" | "response.refusal.done" => {
                return Err(EngineError::code("ai_refused"));
            }
            _ => return Err(malformed()),
        }
        if !holding {
            events.emit(kind, data).await?
        }
    }
    Err(interrupted())
}

async fn publish(items: BTreeMap<u64, Item>, events: &mut Events<'_>) -> Result<Vec<Value>> {
    let mut output = Vec::new();
    let mut sent = Vec::new();
    let mut useful = false;
    for (index, one) in items {
        if index != output.len() as u64 {
            return Err(interrupted());
        }
        let mut item = one.done.ok_or_else(interrupted)?;
        if item["type"] == "function_call" {
            events.check(&item)?;
            if !item["id"].is_string() {
                item["id"] = json!(format!("fc_{}_{index}", events.id))
            }
            useful = true;
        } else if item["type"] == "message" {
            useful |= item["content"].as_array().is_some_and(|a| {
                a.iter()
                    .any(|v| v["text"].as_str().is_some_and(|s| !s.trim().is_empty()))
            });
        }
        sent.push(one.sent);
        output.push(item);
    }
    if !useful {
        return Err(EngineError::code("ai_empty_reply"));
    }
    for (index, item) in output.iter().enumerate() {
        if item["type"] == "function_call" {
            events.call(index, item).await?
        } else if !sent[index] {
            for kind in ["response.output_item.added", "response.output_item.done"] {
                events
                    .emit(kind, json!({"output_index":index,"item":item}))
                    .await?;
            }
        }
    }
    Ok(output)
}
