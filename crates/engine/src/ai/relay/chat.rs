//! Stream text as it arrives. No executable item leaves until the last
//! argument of the last call, a good finish reason and [DONE].

use super::{Bill, EventStream, Events, Thoughts, bad_call, interrupted, malformed, next};
use crate::ai::chat::{Pieces, tokens};
use crate::{EngineError, Result};
use serde_json::{Value, json};

pub(super) async fn read(
    stream: &mut EventStream,
    bill: &mut Bill,
    thoughts: &mut Thoughts,
    events: &mut Events<'_>,
) -> Result<Vec<Value>> {
    let mut pieces = Pieces::default();
    let mut finish = None;
    let mut reasoning = String::new();
    let mut text = String::new();
    let id = format!("msg_{}", events.id);
    while let Some(event) = next(stream).await? {
        if let Some(model) = event["model"].as_str().filter(|s| !s.is_empty()) {
            bill.model = Some(model.to_owned());
        }
        if event["usage"]["completion_tokens"].is_u64()
            && let Some(tokens) = tokens(&event["usage"])
        {
            events.usage(bill, tokens, &event["usage"]["completion_tokens_details"]);
        }
        let choices = event["choices"].as_array().ok_or_else(malformed)?;
        if choices.is_empty() {
            continue;
        }
        let choice = &choices[0];
        if choices.len() != 1 || choice["index"].as_u64().unwrap_or(0) != 0 || finish.is_some() {
            return Err(malformed());
        }
        let delta = &choice["delta"];
        if !delta["refusal"].is_null() {
            return Err(EngineError::code("ai_refused"));
        }
        if !delta["function_call"].is_null() {
            return Err(bad_call());
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            finish = Some(reason.to_owned());
        }
        if !delta["tool_calls"].is_null() {
            let calls = delta["tool_calls"].as_array().ok_or_else(bad_call)?;
            for call in calls {
                if call
                    .get("index")
                    .is_some_and(|v| !v.is_u64() || v.as_u64() > Some(64))
                    || call
                        .get("type")
                        .is_some_and(|v| !v.is_null() && v != "function")
                    || !call["function"].is_object()
                    || ["name", "arguments"].iter().any(|key| {
                        !call["function"][key].is_null() && !call["function"][key].is_string()
                    })
                {
                    return Err(bad_call());
                }
            }
            if !pieces.add(&delta["tool_calls"]) {
                return Err(bad_call());
            }
            bill.begin();
        }
        if !delta["reasoning_content"].is_null() {
            reasoning.push_str(delta["reasoning_content"].as_str().ok_or_else(malformed)?);
            bill.begin();
        }
        if delta["content"].is_null() {
            continue;
        }
        let part = delta["content"].as_str().ok_or_else(malformed)?;
        if part.is_empty() {
            continue;
        }
        bill.begin();
        if text.is_empty() {
            events
                .emit(
                    "response.output_item.added",
                    json!({"output_index":0,"item":{
                "type":"message","id":id,"role":"assistant","status":"in_progress","content":[]}}),
                )
                .await?;
            events
                .emit(
                    "response.content_part.added",
                    json!({"output_index":0,"content_index":0,
                "item_id":id,"part":{"type":"output_text","text":"","annotations":[]}}),
                )
                .await?;
        }
        text.push_str(part);
        events
            .emit(
                "response.output_text.delta",
                json!({"output_index":0,"content_index":0,"item_id":id,"delta":part}),
            )
            .await?;
    }
    match finish.as_deref() {
        Some("length") => return Err(EngineError::code("ai_reply_cut")),
        Some("content_filter") => return Err(EngineError::code("ai_refused")),
        // Some Ollama versions use stop for tools. Check every argument below.
        Some("stop") => {}
        Some("tool_calls") if !pieces.0.is_empty() => {}
        _ => return Err(interrupted()),
    }
    let mut output = Vec::new();
    if !text.is_empty() {
        let part = json!({"type":"output_text","text":text,"annotations":[]});
        let item = json!({"type":"message","id":id,"role":"assistant","status":"completed","content":[part]});
        events
            .emit(
                "response.output_text.done",
                json!({"output_index":0,"content_index":0,"item_id":id,"text":text}),
            )
            .await?;
        events
            .emit(
                "response.content_part.done",
                json!({"output_index":0,"content_index":0,"item_id":id,"part":part}),
            )
            .await?;
        events
            .emit(
                "response.output_item.done",
                json!({"output_index":0,"item":item}),
            )
            .await?;
        output.push(item);
    }
    let first = output.len();
    for (index, (call, name, args)) in pieces.0.into_iter().enumerate() {
        let item = json!({"type":"function_call","status":"completed","id":format!("fc_{}_{index}",events.id),
            "call_id":call,"name":name,"arguments":args});
        events.check(&item)?;
        output.push(item);
    }
    if output.is_empty() || first == output.len() && text.trim().is_empty() {
        return Err(EngineError::code("ai_empty_reply"));
    }
    thoughts.remember(&text, &output[first..], reasoning);
    for (index, item) in output.iter().enumerate().skip(first) {
        events.call(index, item).await?;
    }
    Ok(output)
}
