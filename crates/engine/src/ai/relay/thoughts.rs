//! A call id may be reused after compaction. Match the entire assistant
//! message and its history, without keeping another copy of the conversation.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Thoughts {
    prefix: Sha256,
    batches: HashMap<[u8; 32], String>,
}

pub(super) fn chat_call(item: &Value) -> Value {
    json!({"type":"function","id":item["call_id"],
        "function":{"name":item["name"],"arguments":item["arguments"]}})
}

fn append(prefix: &mut Sha256, message: &Value) {
    prefix.update(message.to_string());
    prefix.update([0]);
}

impl Thoughts {
    pub(super) fn replay(&mut self, history: &mut [Value]) {
        let mut previous = std::mem::take(&mut self.batches);
        self.prefix = Sha256::new();
        for message in history {
            append(&mut self.prefix, message);
            if message["tool_calls"].is_array() {
                let key: [u8; 32] = self.prefix.clone().finalize().into();
                if let Some(text) = previous.remove(&key) {
                    message["reasoning_content"] = json!(text);
                    self.batches.insert(key, text);
                }
            }
        }
        // Anything still in previous has left the history.
    }

    pub(super) fn remember(&mut self, text: &str, calls: &[Value], reasoning: String) {
        if calls.is_empty() || reasoning.is_empty() {
            return;
        }
        let content = (!text.is_empty()).then_some(text);
        let batch = json!({"role":"assistant","content":content,
            "tool_calls":calls.iter().map(chat_call).collect::<Vec<_>>()});
        append(&mut self.prefix, &batch);
        self.batches
            .insert(self.prefix.clone().finalize().into(), reasoning);
    }
}
