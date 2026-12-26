//! What a model has to answer when it tidies up the board.

use serde_json::{Value, json};

pub(super) fn schema() -> Value {
    let numbers = json!({ "type": "array", "items": { "type": "integer" } });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["overview", "cards", "order"],
        "properties": {
            "overview": { "type": "string" },
            "order": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["card", "reason"],
                    "properties": {
                        "card": { "type": "string" },
                        "reason": { "type": "string" }
                    }
                }
            },
            "cards": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["title", "note", "stage", "conversations", "replaces"],
                    "properties": {
                        "title": { "type": "string" },
                        "note": { "type": "string" },
                        "stage": { "type": "string", "enum": ["idea", "planned", "doing", "done"] },
                        "conversations": numbers,
                        "replaces": numbers
                    }
                }
            }
        }
    })
}
