//! Replies that the program reads: how they are asked for and how they are read.

use owo_git_domain::prompt::{ConflictReply, ReplyKind};
use serde_json::{Value, json};

use crate::error::{EngineError, Result};

/// The JSON schema a provider has to follow, if the program reads the reply.
pub fn schema(kind: ReplyKind) -> Option<Value> {
    match kind {
        ReplyKind::Text => None,
        ReplyKind::Conflicts => Some(conflict_schema()),
    }
}

pub fn read_conflicts(reply: &str) -> Result<ConflictReply> {
    serde_json::from_str(json_part(reply))
        .map_err(|error| EngineError::new("ai_bad_reply", error.to_string()))
}

fn conflict_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["summary", "conflicts", "checks"],
        "properties": {
            "summary": { "type": "string" },
            "conflicts": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["number", "choice", "content", "reason", "confidence"],
                    "properties": {
                        "number": { "type": "integer" },
                        "choice": { "type": "string", "enum": ["ours", "theirs", "both", "custom"] },
                        "content": { "type": "string" },
                        "reason": { "type": "string" },
                        "confidence": { "type": "string", "enum": ["high", "medium", "low"] }
                    }
                }
            },
            "checks": { "type": "array", "items": { "type": "string" } }
        }
    })
}

/// Some local models wrap JSON in a code fence or add a sentence around it.
pub fn json_part(reply: &str) -> &str {
    match (reply.find('{'), reply.rfind('}')) {
        (Some(start), Some(end)) if start < end => &reply[start..=end],
        _ => reply,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use owo_git_domain::prompt::{Choice, Confidence};

    #[test]
    fn reads_json_with_a_sentence_and_a_fence_around_it() {
        let reply = r#"Sure: ```json
            {"summary":"s","checks":[],"conflicts":[
            {"number":1,"choice":"ours","content":"","reason":"r","confidence":"high"}]}```"#;
        let read = read_conflicts(reply).unwrap();
        assert_eq!(read.summary, "s");
        assert_eq!(read.conflicts[0].choice, Choice::Ours);
        assert_eq!(read.conflicts[0].confidence, Confidence::High);
    }

    #[test]
    fn says_when_a_reply_cannot_be_read() {
        assert_eq!(read_conflicts("no json").unwrap_err().code, "ai_bad_reply");
    }
}
