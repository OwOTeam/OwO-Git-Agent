//! How a tool is described, and how its arguments are read.

use serde_json::{Value, json};

use super::TOOLS;
use crate::error::{EngineError, Result};

pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub arguments: &'static [Argument],
}

pub struct Argument {
    pub name: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    pub needed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Number,
    Flag,
    /// Several texts.
    List,
}

pub(in crate::workspace) const PATH: &str = "Path from the top of the project, such as src/main.rs";

pub(in crate::workspace) const fn text(
    name: &'static str,
    about: &'static str,
    needed: bool,
) -> Argument {
    Argument {
        name,
        about,
        kind: Kind::Text,
        needed,
    }
}

pub(in crate::workspace) const fn list(name: &'static str, about: &'static str) -> Argument {
    Argument {
        name,
        about,
        kind: Kind::List,
        needed: true,
    }
}

pub(in crate::workspace) const fn number(name: &'static str, about: &'static str) -> Argument {
    Argument {
        name,
        about,
        kind: Kind::Number,
        needed: false,
    }
}

pub(in crate::workspace) const fn flag(name: &'static str, about: &'static str) -> Argument {
    Argument {
        name,
        about,
        kind: Kind::Flag,
        needed: false,
    }
}

/// The arguments an agent or a model has written.
#[derive(Clone, Copy)]
pub(in crate::workspace) struct Input<'a>(pub &'a Value);

impl<'a> Input<'a> {
    fn value(self, name: &str) -> &'a Value {
        if name == "path" && self.0.get(name).is_none() {
            for alias in ["file", "file_path", "filepath", "filename"] {
                if let Some(value) = self.0.get(alias) {
                    return value;
                }
            }
        }
        &self.0[name]
    }

    /// `None` if it is missing or empty.
    pub fn text(self, name: &str) -> Option<&'a str> {
        self.value(name).as_str().filter(|text| !text.is_empty())
    }

    pub fn need(self, name: &str) -> Result<&'a str> {
        self.text(name)
            .ok_or_else(|| EngineError::new("bad_request", name))
    }

    /// Some models write numbers as text.
    pub fn whole(self, name: &str) -> Option<usize> {
        let value = &self.0[name];
        let number = value.as_u64().map(|number| number as usize);
        number.or_else(|| value.as_str()?.parse().ok())
    }

    pub fn flag(self, name: &str) -> bool {
        self.0[name] == true
    }
}

impl Tool {
    /// What the arguments look like, as a JSON schema.
    pub fn schema(&self) -> Value {
        let fields = self.arguments.iter().map(|argument| {
            let kind = match argument.kind {
                Kind::Text => "string",
                Kind::Number => "integer",
                Kind::Flag => "boolean",
                Kind::List => "array",
            };
            let mut field = json!({ "type": kind, "description": argument.about });
            if self.name == "ask_talk" {
                match argument.name {
                    "agent" => field["enum"] = json!(["claude", "codex"]),
                    "question" => {
                        field["minLength"] = json!(1);
                        field["maxLength"] = json!(4000);
                    }
                    _ => {}
                }
            }
            if argument.kind == Kind::List {
                field["items"] = json!({ "type": "string" });
            }
            (argument.name.to_owned(), field)
        });
        let needed = self.arguments.iter().filter(|argument| argument.needed);
        let needed: Vec<&str> = needed.map(|argument| argument.name).collect();
        json!({ "type": "object", "properties": fields.collect::<serde_json::Map<_, _>>(),
            "required": needed, "additionalProperties": false })
    }
}

/// Tells an agent what to repair in its call.
pub(super) fn check_call(name: &str, input: &Value) -> Result<()> {
    let wrong = |why: String| Err(EngineError::new("bad_request", why));
    let Some(tool) = TOOLS.iter().find(|tool| tool.name == name) else {
        let names: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
        return wrong(format!(
            "there is no tool \"{name}\", only {}",
            names.join(", ")
        ));
    };
    for argument in tool.arguments.iter().filter(|argument| argument.needed) {
        let given = Input(input).value(argument.name);
        if given.is_null() || given == "" {
            return wrong(format!(
                "\"{}\" is missing: {}",
                argument.name, argument.about
            ));
        }
    }
    Ok(())
}
