//! Version 1.0.0 still reads each of its files after the current program has
//! changed it. A failed update goes back to it, and it refuses what it does not
//! know (ADR-0061). Each test begins with a file of 1.0.0 in which everything
//! has a value: what is missing could not show that something is new.

mod board;
mod found;
mod services;
mod settings;
mod talk;
mod work;

use std::collections::BTreeSet;
use std::sync::Arc;

use owo_git_domain::board::Agent;
use owo_git_engine::EngineError;
use owo_git_engine::store::{Home, read_json};
use owo_git_engine::workspace::Workspace;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::version_1_0_0::File;

/// Fields and words that the current types have, but that never get into a file
/// of 1.0.0: the program keeps them in another one. Whoever adds one here also
/// writes a test that uses it and reads the file with the types of 1.0.0.
const KEPT_ELSEWHERE: &[&str] = &["context"];

/// Seconds, and the same in words. Nothing has expired by then.
const LATER: i64 = 4_102_444_800;
const LATER_TEXT: &str = "2100-01-01T00:00:00Z";

struct Disk(TempDir);

impl Disk {
    fn new() -> Self {
        Disk(tempfile::tempdir().unwrap())
    }

    fn open(&self) -> Arc<Workspace> {
        super::open(self.0.path())
    }

    /// Whether the program would start.
    fn starts(&self) -> Result<(), EngineError> {
        Workspace::open(Home::isolated_in(self.0.path())).map(drop)
    }

    fn put(&self, file: &str, content: &Value) {
        let file = self.0.path().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = json!({ "schema_version": 1, "content": content }).to_string();
        std::fs::write(file, text).unwrap();
    }

    /// What version 1.0.0 finds in a file.
    fn read<T: DeserializeOwned + Serialize>(&self, file: &str) -> Value {
        let text = std::fs::read_to_string(self.0.path().join(file)).unwrap();
        let read: Result<File<T>, _> = serde_json::from_str(&text);
        let read = read.unwrap_or_else(|error| {
            panic!("1.0.0 cannot open {file}: {error}. What is new belongs into another file, see ADR-0059.\n{text}")
        });
        assert_eq!(read.schema_version, 1);
        json!(read.content)
    }

    /// Puts something unknown into each part of the file, and compares the
    /// complaints: they name all fields and words that are known there. So this
    /// also finds a new one that is not written yet, and those of types that a
    /// test cannot reach.
    fn knows_the_same<T: DeserializeOwned + Serialize>(
        &self,
        file: &str,
        content: &Value,
        program: impl Fn() -> Result<(), EngineError>,
    ) {
        assert_complete::<T>(content);
        let mut compared = 0;
        for damaged in damaged(content) {
            self.put(file, &damaged);
            let old = serde_json::from_value::<T>(damaged).map(drop);
            let old = known(&old.map_err(|error| error.to_string()));
            if old.is_empty() {
                continue;
            }
            let mut new = known(&program().map_err(|error| error.to_string()));
            new.retain(|name| !KEPT_ELSEWHERE.contains(&&name[..]));
            assert_eq!(
                new, old,
                "{file}: left is what the program knows now, right is what 1.0.0 knows. It cannot \
                 open a file with more, so that belongs into another one, see ADR-0059."
            );
            compared += 1;
        }
        assert!(compared > 0, "{file}");
        self.put(file, content);
    }
}

/// The same for a type that this test can name.
fn knows_the_same<New, Old>(content: &Value)
where
    New: DeserializeOwned,
    Old: DeserializeOwned + Serialize,
{
    let disk = Disk::new();
    let file = disk.0.path().join("one.json");
    let program = || read_json::<New>(&file).map(drop);
    disk.put("one.json", content);
    program().unwrap();
    disk.knows_the_same::<Old>("one.json", content, program);
}

/// Nothing is left out, and nothing is empty.
fn assert_complete<T: DeserializeOwned + Serialize>(content: &Value) {
    let read: T = serde_json::from_value(content.clone()).unwrap();
    assert_eq!(json!(read), *content);
    assert_filled(content, "");
}

fn assert_filled(value: &Value, place: &str) {
    let filled = match value {
        Value::Null => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(all) => {
            all.iter().for_each(|one| assert_filled(one, place));
            !all.is_empty()
        }
        Value::Object(all) => {
            for (name, one) in all {
                assert_filled(one, &format!("{place}/{name}"));
            }
            !all.is_empty()
        }
        _ => true,
    };
    // A board keeps itself as it was before, but only once.
    assert!(filled || place == "/before/before", "{place} is empty");
}

/// Every version of it with one thing that nobody knows.
fn damaged(value: &Value) -> Vec<Value> {
    let mut all = Vec::new();
    match value {
        Value::String(_) => all.push(json!("?")),
        Value::Array(list) => {
            for (at, one) in list.iter().enumerate() {
                for other in damaged(one) {
                    let mut list = list.clone();
                    list[at] = other;
                    all.push(Value::Array(list));
                }
            }
        }
        Value::Object(fields) => {
            let mut more = fields.clone();
            more.insert("?".to_owned(), Value::Null);
            all.push(Value::Object(more));
            for (name, one) in fields {
                for other in damaged(one) {
                    let mut fields = fields.clone();
                    fields.insert(name.clone(), other);
                    all.push(Value::Object(fields));
                }
            }
        }
        _ => {}
    }
    all
}

/// All names in "unknown field `?`, expected one of `a`, `b`".
fn known(read: &Result<(), String>) -> BTreeSet<String> {
    let Err(message) = read else {
        return BTreeSet::new();
    };
    let start = ["unknown field", "unknown variant"].map(|words| message.find(words));
    let Some(start) = start.into_iter().flatten().min() else {
        return BTreeSet::new();
    };
    let names = message[start..].split('`').skip(1).step_by(2);
    names.map(str::to_owned).collect()
}

/// `content` with other values at some places, such as `/repos/0/name`.
fn with(content: &Value, changes: &[(&str, Value)]) -> Value {
    let mut content = content.clone();
    for (place, value) in changes {
        let old = content.pointer_mut(place);
        *old.unwrap_or_else(|| panic!("nothing at {place}")) = value.clone();
    }
    content
}

/// Without some fields, as the program writes it.
fn without(content: &Value, names: &[&str]) -> Value {
    let mut content = content.clone();
    let fields = content.as_object_mut().unwrap();
    fields.retain(|name, _| !names.contains(&&name[..]));
    content
}

/// How 1.0.0 understands a file in which something is left out.
fn seen<T: DeserializeOwned + Serialize>(content: &Value) -> Value {
    json!(serde_json::from_value::<T>(content.clone()).unwrap())
}

#[test]
fn a_new_field_or_word_is_noticed() {
    use crate::version_1_0_0::work::Check;
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Newer {
        command: String,
        rounds: u32,
        #[serde(default)]
        why: Option<Agent>,
    }
    let sample = json!({ "command": "make", "rounds": 2 });
    let found = std::panic::catch_unwind(|| knows_the_same::<Newer, Check>(&sample));
    let found = found.unwrap_err();
    let message = found.downcast_ref::<String>().unwrap();
    assert!(
        message.contains("why") && message.contains("ADR-0059"),
        "{message}"
    );
}
