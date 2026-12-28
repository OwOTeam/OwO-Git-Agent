//! Optional explanations per message and tool, beside the original conversation.
//! A crash between writes or a downgrade may leave the two files out of step.

use std::collections::BTreeMap;
use std::path::Path;

use owo_git_domain::chat::Used;
use owo_git_domain::diff::fingerprint;
use serde::{Deserialize, Serialize};

use super::Said;
use crate::ai::ToolReason;
use crate::store::{read_json, second_of_chat, write_second};

type Reasons = BTreeMap<usize, ForAnswer>;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ForAnswer {
    tools: String,
    reasons: Vec<Option<ToolReason>>,
}

fn tools(used: &[Used]) -> String {
    fingerprint(&serde_json::to_vec(used).unwrap_or_default())
}

pub(super) fn attach(first: &Path, messages: &mut [Said]) {
    let Ok(Some(entries)) = read_json::<Reasons>(&second_of_chat(first)) else {
        return;
    };
    for (number, entry) in entries {
        if let Some(message) = messages.get_mut(number)
            && entry.reasons.len() == message.used.len()
            && entry.tools == tools(&message.used)
        {
            message.reasons = entry.reasons;
        }
    }
}

pub(super) fn append(first: &Path, number: usize, used: &[Used], reasons: &[Option<ToolReason>]) {
    let file = second_of_chat(first);
    // Never overwrite an unreadable or newer file, or lose an answer because of it.
    let Ok(entries) = read_json::<Reasons>(&file) else {
        return;
    };
    let mut entries = entries.unwrap_or_default();
    entries.retain(|at, _| *at < number);
    if reasons.iter().any(Option::is_some) {
        entries.insert(
            number,
            ForAnswer {
                tools: tools(used),
                reasons: reasons.to_vec(),
            },
        );
    }
    if let Err(error) = write_second(&file, &entries) {
        tracing::warn!(code = error.code, "could not save chat tool reasons");
    }
}
