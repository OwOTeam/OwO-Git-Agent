//! Tools a model may use while it answers, in a form no provider has. Each
//! wire format translates it.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub about: String,
    /// JSON schema of the arguments, an object.
    pub schema: Value,
}

/// The model wants to use a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    /// `None` if the model wrote something that is not JSON.
    pub input: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The id of the call.
    pub id: String,
    pub text: String,
    pub failed: bool,
}

/// The model asked for something and got it. Then it goes on.
#[derive(Debug, Clone, PartialEq)]
pub struct Round {
    /// What the model said, exactly as its provider wants to see it again.
    /// Thoughts are part of it, and are refused if anything is missing.
    pub said: Value,
    pub outcomes: Vec<Outcome>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    /// Empty when the answer is complete.
    pub calls: Vec<Call>,
    /// For `Round::said`.
    pub said: Value,
}

/// Arguments come as text. Without any, some models write nothing at all.
pub fn read_input(text: &str) -> Option<Value> {
    if text.trim().is_empty() {
        return Some(Value::Object(serde_json::Map::new()));
    }
    let value: Value = serde_json::from_str(text).ok()?;
    value.is_object().then_some(value)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_arguments_and_notices_broken_ones() {
        assert_eq!(read_input(r#"{"a":1}"#), Some(json!({ "a": 1 })));
        assert_eq!(read_input(""), Some(json!({})));
        for broken in [r#"{"a":"#, "[1]", "text"] {
            assert_eq!(read_input(broken), None, "{broken}");
        }
    }
}
