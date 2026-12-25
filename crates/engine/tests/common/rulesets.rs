//! Rulesets of a stand-in for GitHub. It behaves as the real one did on
//! 2026-12-25 (ADR-0047): what is left out stays, options that are missing get
//! their default, and a new rule nobody knows is refused.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::hub::{Answer, answer, not_found};

const KNOWN: [&str; 7] = [
    "deletion",
    "non_fast_forward",
    "required_signatures",
    "required_linear_history",
    "pull_request",
    "required_status_checks",
    "merge_queue",
];

#[derive(Default)]
pub struct Rulesets {
    pub sets: BTreeMap<u64, Value>,
    pub last: u64,
    /// Rules that only the other interface counts.
    pub hidden: u64,
    /// The account may only read.
    pub reads_only: bool,
    /// GitHub keeps rulesets, but does not follow them.
    pub idle: bool,
    pub people: usize,
    /// The connection breaks after such a request.
    pub breaks_at: Option<&'static str>,
    /// And it breaks before the request has arrived.
    pub too_early: bool,
}

impl Rulesets {
    pub fn with(id: u64, set: Value) -> Self {
        let mut all = Rulesets {
            people: 2,
            last: id,
            ..Rulesets::default()
        };
        all.put(id, set);
        all
    }

    /// As it would be after somebody has saved it on the page of GitHub.
    pub fn put(&mut self, id: u64, mut set: Value) {
        set["id"] = json!(id);
        set["target"] = json!("branch");
        if set["source_type"].is_null() {
            set["source_type"] = json!("Repository");
            set["source"] = json!("ann/demo");
        }
        self.sets.insert(id, set);
    }

    fn shown(&self, set: &Value) -> Value {
        let mut set = set.clone();
        let can = set["bypass_actors"]
            .as_array()
            .is_some_and(|all| all.iter().any(|one| one["actor_id"] == 5));
        set["current_user_can_bypass"] = json!(if can { "always" } else { "never" });
        if self.reads_only {
            let set = set.as_object_mut().unwrap();
            set.remove("bypass_actors");
            set.remove("current_user_can_bypass");
        }
        set
    }

    fn at_work(&self) -> Vec<Value> {
        let mut found = Vec::new();
        for (id, set) in &self.sets {
            let main = set["conditions"]["ref_name"]["include"] == json!(["refs/heads/main"]);
            if set["enforcement"] != "active" || !main || self.idle {
                continue;
            }
            for rule in set["rules"].as_array().unwrap() {
                let mut rule = rule.clone();
                rule["ruleset_id"] = json!(id);
                rule["ruleset_source_type"] = set["source_type"].clone();
                rule["ruleset_source"] = set["source"].clone();
                found.push(rule);
            }
        }
        found
    }

    pub fn reply(&mut self, line: &str, body: &str) -> Answer {
        let method = line.split_once(' ').unwrap().0;
        let breaks = self.breaks_at == Some(method) && !line.ends_with("/graphql");
        if breaks && self.too_early {
            return answer(0, Value::Null);
        }
        let answered = self.know(line, body);
        if breaks {
            return answer(0, Value::Null);
        }
        answered
    }

    fn know(&mut self, line: &str, body: &str) -> Answer {
        let (method, address) = line.split_once(' ').unwrap();
        if address == "/user" {
            return answer(200, json!({ "login": "ann" }));
        }
        if address == "/graphql" {
            return self.graphql(body);
        }
        let Some(path) = address.strip_prefix("/repos/ann/demo") else {
            return not_found();
        };
        let id = path
            .strip_prefix("/rulesets/")
            .and_then(|id| id.parse().ok());
        match (method, path) {
            ("GET", "") => answer(
                200,
                json!({ "name": "demo", "owner": { "login": "ann" },
                "private": self.idle, "default_branch": "main" }),
            ),
            ("GET", "/branches/main") => answer(
                200,
                json!({ "name": "main", "protected": !self.at_work().is_empty() }),
            ),
            ("GET", _) if path.starts_with("/rules/branches/main?") => {
                answer(200, Value::Array(self.at_work()))
            }
            ("GET", _) if path.starts_with("/rulesets?") => {
                answer(200, self.sets.values().cloned().collect())
            }
            ("GET", _) if path.starts_with("/pulls?") => {
                answer(200, json!([{ "head": { "sha": "abc" } }]))
            }
            ("GET", _) if path.starts_with("/commits/abc/check-runs") => {
                answer(200, json!({ "check_runs": [{ "name": "build" }] }))
            }
            ("GET", _) if path.starts_with("/commits/main/status") => {
                answer(200, json!({ "statuses": [{ "context": "lint" }] }))
            }
            ("GET", _) if path.starts_with("/collaborators?") => {
                answer(200, vec![json!({ "login": "x" }); self.people].into())
            }
            ("POST", "/rulesets") => {
                self.last += 1;
                let id = self.last;
                self.write(id, &json!({}), body, 201)
            }
            ("GET", _) => match id.and_then(|id: u64| self.sets.get(&id)) {
                Some(set) => answer(200, self.shown(set)),
                None => not_found(),
            },
            ("PUT", _) => match id.and_then(|id: u64| Some((id, self.sets.get(&id)?.clone()))) {
                Some((id, old)) => self.write(id, &old, body, 200),
                None => not_found(),
            },
            ("DELETE", _) => match id.and_then(|id| self.sets.remove(&id)) {
                Some(_) => answer(204, Value::Null),
                None => not_found(),
            },
            _ => not_found(),
        }
    }

    fn write(&mut self, id: u64, old: &Value, body: &str, status: u16) -> Answer {
        let sent: Value = serde_json::from_str(body).unwrap();
        let mut set = old.clone();
        for (name, value) in sent.as_object().unwrap() {
            set[name] = value.clone();
        }
        let taken = |(other, kept): (&u64, &Value)| *other != id && kept["name"] == set["name"];
        if self.sets.iter().any(taken) {
            return answer(
                422,
                json!({ "message": "Validation Failed",
                "errors": ["Name must be unique"] }),
            );
        }
        let before = old["rules"].as_array().cloned().unwrap_or_default();
        for rule in set["rules"].as_array_mut().unwrap() {
            let kind = rule["type"].as_str().unwrap().to_owned();
            let was_there = before.iter().any(|one| one["type"] == rule["type"]);
            if !KNOWN.contains(&kind.as_str()) && !was_there {
                return answer(422, json!({ "message": "Invalid request." }));
            }
            if kind == "pull_request" {
                let options = &mut rule["parameters"];
                if options["required_review_thread_resolution"].is_null() {
                    return answer(422, json!({ "message": "Invalid request." }));
                }
                for (name, value) in [
                    ("required_reviewers", json!([])),
                    (
                        "require_extra_approval_for_unattributed_changes",
                        json!(true),
                    ),
                    (
                        "allowed_merge_methods",
                        json!(["merge", "squash", "rebase"]),
                    ),
                ] {
                    if options[name].is_null() {
                        options[name] = value;
                    }
                }
            }
        }
        self.put(id, set);
        answer(status, self.shown(&self.sets[&id]))
    }

    fn graphql(&self, body: &str) -> Answer {
        let nodes = self.sets.iter().map(|(id, set)| {
            let count = set["rules"].as_array().unwrap().len() as u64;
            json!({ "databaseId": id, "rules": { "totalCount": count + self.hidden } })
        });
        let sets =
            json!({ "pageInfo": { "hasNextPage": false }, "nodes": nodes.collect::<Vec<_>>() });
        let older = json!({ "branchProtectionRule": null, "refUpdateRule": null });
        let repository = match body.contains("rulesets(") {
            true => json!({ "rulesets": sets }),
            false => json!({ "viewerCanAdminister": !self.reads_only, "ref": older }),
        };
        answer(200, json!({ "data": { "repository": repository } }))
    }
}
