//! Keeps the source, the error registry and `docs/api/openapi.json` together.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use owo_git_domain::codes;
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sources(folder: &Path, text: &mut String) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, text);
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            text.push_str(&std::fs::read_to_string(path).unwrap());
        }
    }
}

/// The text between two quotation marks that follow `start`.
fn quoted_after<'a>(text: &'a str, start: &str) -> Vec<(&'a str, &'a str)> {
    text.split(start)
        .skip(1)
        .filter_map(|rest| {
            let rest = rest.trim_start().strip_prefix('"')?;
            rest.split_once('"')
        })
        .collect()
}

#[test]
fn every_route_is_in_the_contract_and_the_other_way_round() {
    let mut code = String::new();
    sources(&root().join("crates/app/src/api"), &mut code);
    let mut routes = BTreeSet::new();
    for (path, rest) in quoted_after(&code, ".route(") {
        let handlers = &rest[..rest.find("\n        .").unwrap_or(rest.len()).min(200)];
        for method in ["get", "post", "put", "delete"] {
            if handlers.contains(&format!("{method}(")) {
                routes.insert(format!("{method} {path}"));
            }
        }
    }
    let file = std::fs::read_to_string(root().join("docs/api/openapi.json")).unwrap();
    let contract: Value = serde_json::from_str(&file).unwrap();
    let documented: BTreeSet<String> = contract["paths"]
        .as_object()
        .unwrap()
        .iter()
        .flat_map(|(path, methods)| {
            let methods = methods.as_object().unwrap().keys();
            methods.map(move |method| format!("{method} {path}"))
        })
        .collect();
    assert_eq!(routes, documented);
    assert_eq!(contract["info"]["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn every_error_is_registered() {
    let mut code = String::new();
    for name in ["domain", "engine", "app"] {
        sources(&root().join("crates").join(name).join("src"), &mut code);
    }
    let mut used = 0;
    for start in ["EngineError::new(", "EngineError::code("] {
        for (name, _) in quoted_after(&code, start) {
            assert_eq!(codes::find(name).name, name, "add it to codes/");
            used += 1;
        }
    }
    assert!(used > 60, "the search no longer finds the errors");
}

#[test]
fn the_trial_requires_a_preview_and_task_totals_match_the_detail() {
    let file = std::fs::read_to_string(root().join("docs/api/openapi.json")).unwrap();
    let api: Value = serde_json::from_str(&file).unwrap();
    let trial = &api["paths"]["/agents/tries"]["post"]["requestBody"]["content"]["application/json"]
        ["schema"];
    for field in ["provider", "model", "seen_route"] {
        assert!(
            trial["required"]
                .as_array()
                .unwrap()
                .iter()
                .any(|name| name == field)
        );
        assert_eq!(trial["properties"][field]["type"], "string");
    }
    let schemas = &api["components"]["schemas"];
    for view in ["TaskSummary", "Task"] {
        assert_eq!(
            schemas[view]["properties"]["bill"]["$ref"],
            "#/components/schemas/TaskBill"
        );
    }
    assert!(
        schemas["TaskBill"]["properties"]["cost"]["anyOf"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["type"] == "null")
    );
}
