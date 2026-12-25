//! The JSON of a ruleset. What is changed is changed in the text that GitHub
//! gave, and never written anew from what this program understands: an option
//! that is left out goes back to its default without a word (ADR-0047).

use owo_git_domain::branch_rules::{Demand, Wish, can_change};
use serde_json::{Map, Value, json};

use super::rulesets::demands;
use super::{list, text};

/// The number of the role that manages a repository.
const ADMINS: u64 = 5;

/// What a ruleset says, sorted by whether it can be changed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub name: String,
    pub on: bool,
    /// Patterns such as `refs/heads/main` or `~DEFAULT_BRANCH`.
    pub branches: Vec<String>,
    pub except: Vec<String>,
    pub wish: Wish,
    /// The administrators of the repository may do it anyway.
    pub admins: bool,
    /// Stay as they are.
    pub others: Vec<Demand>,
    /// Further people and programs with an exception. They stay, too.
    pub more_exceptions: usize,
}

pub fn read(set: &Value) -> Said {
    let all: Vec<Demand> = list(&set["rules"], demands).into_iter().flatten().collect();
    let actors = set["bypass_actors"].as_array();
    let actors = actors.map(Vec::as_slice).unwrap_or_default();
    let admins = actors.iter().filter(|actor| is_admins(actor)).count();
    Said {
        name: text(&set["name"]),
        on: set["enforcement"] == "active",
        branches: list(&set["conditions"]["ref_name"]["include"], text),
        except: list(&set["conditions"]["ref_name"]["exclude"], text),
        wish: Wish::of(&all),
        admins: admins > 0,
        others: all.into_iter().filter(|one| !can_change(one)).collect(),
        more_exceptions: actors.len() - admins,
    }
}

fn is_admins(actor: &Value) -> bool {
    actor["actor_type"] == "RepositoryRole" && actor["actor_id"] == ADMINS
}

fn admins_may() -> Value {
    json!({ "actor_id": ADMINS, "actor_type": "RepositoryRole", "bypass_mode": "always" })
}

/// A new ruleset for one branch.
pub fn new(name: &str, branch: &str, wish: &Wish, admins: bool) -> Value {
    let actors = if admins {
        vec![admins_may()]
    } else {
        Vec::new()
    };
    json!({
        "name": name,
        "target": "branch",
        "enforcement": "active",
        "conditions": { "ref_name": { "include": [format!("refs/heads/{branch}")], "exclude": [] } },
        "bypass_actors": actors,
        "rules": rules_after(&[], &Wish::default(), wish),
    })
}

/// Only what is different. What GitHub does not get stays as it is, so nobody
/// loses what they changed somewhere else in the meantime.
pub fn change(set: &Value, name: &str, wish: &Wish, admins: bool) -> Value {
    let said = read(set);
    let mut body = Map::new();
    if said.name != name {
        body.insert("name".to_owned(), json!(name));
    }
    if said.admins != admins {
        let mut actors = set["bypass_actors"].as_array().cloned().unwrap_or_default();
        actors.retain(|actor| !is_admins(actor));
        actors.extend(admins.then(admins_may));
        body.insert("bypass_actors".to_owned(), Value::Array(actors));
    }
    if said.wish != *wish {
        let old = set["rules"].as_array().map(Vec::as_slice);
        let rules = rules_after(old.unwrap_or_default(), &said.wish, wish);
        body.insert("rules".to_owned(), Value::Array(rules));
    }
    Value::Object(body)
}

/// Everything that can be sent, to put a ruleset back as it was.
pub fn whole(set: &Value) -> Value {
    let names = [
        "name",
        "target",
        "enforcement",
        "conditions",
        "bypass_actors",
        "rules",
    ];
    let kept = names.iter().filter_map(|&name| {
        let value = set.get(name)?;
        Some((name.to_owned(), value.clone()))
    });
    Value::Object(kept.collect())
}

/// What a ruleset looks like once GitHub has taken a change.
pub fn with(set: &Value, change: &Value) -> Value {
    let mut set = set.clone();
    for (name, value) in change.as_object().into_iter().flatten() {
        set[name] = value.clone();
    }
    set
}

fn rules_after(old: &[Value], before: &Wish, after: &Wish) -> Vec<Value> {
    let mut rules = old.to_vec();
    for (kind, was, is) in [
        ("deletion", before.no_deletion, after.no_deletion),
        (
            "non_fast_forward",
            before.no_force_push,
            after.no_force_push,
        ),
        ("required_signatures", before.signatures, after.signatures),
        (
            "required_linear_history",
            before.no_merge_commits,
            after.no_merge_commits,
        ),
    ] {
        if was && !is {
            rules.retain(|rule| rule["type"] != kind);
        }
        if is && !was {
            rules.push(json!({ "type": kind }));
        }
    }
    pull_request(&mut rules, before, after);
    checks(&mut rules, before, after);
    rules
}

fn pull_request(rules: &mut Vec<Value>, before: &Wish, after: &Wish) {
    if !after.pull_request {
        if before.pull_request {
            rules.retain(|rule| rule["type"] != "pull_request");
        }
        return;
    }
    if !before.pull_request {
        // GitHub refuses it if one of these is missing.
        rules.push(json!({ "type": "pull_request", "parameters": {
            "required_approving_review_count": after.approvals,
            "dismiss_stale_reviews_on_push": false,
            "require_code_owner_review": false,
            "require_last_push_approval": false,
            "required_review_thread_resolution": after.conversations,
        } }));
        return;
    }
    for rule in rules
        .iter_mut()
        .filter(|rule| rule["type"] == "pull_request")
    {
        let options = &mut rule["parameters"];
        if before.approvals != after.approvals {
            options["required_approving_review_count"] = json!(after.approvals);
        }
        if before.conversations != after.conversations {
            options["required_review_thread_resolution"] = json!(after.conversations);
        }
    }
}

fn checks(rules: &mut Vec<Value>, before: &Wish, after: &Wish) {
    if before.checks == after.checks {
        return;
    }
    const KIND: &str = "required_status_checks";
    let mut added: Vec<Value> = after
        .checks
        .difference(&before.checks)
        .map(|name| json!({ "context": name }))
        .collect();
    for rule in rules.iter_mut().filter(|rule| rule["type"] == KIND) {
        // Some say which program has to report the result. That stays.
        if let Some(asked) = rule["parameters"][KIND].as_array_mut() {
            asked.retain(|check| after.checks.contains(&text(&check["context"])));
            asked.append(&mut added);
        }
    }
    if !added.is_empty() {
        rules.push(json!({ "type": KIND, "parameters": {
            "strict_required_status_checks_policy": false,
            KIND: added,
        } }));
    }
    if after.checks.is_empty() {
        rules.retain(|rule| rule["type"] != KIND);
    }
}

/// Whether GitHub keeps what was sent. It adds options of its own.
pub fn holds(kept: &Value, sent: &Value) -> bool {
    match (kept, sent) {
        (Value::Object(kept), Value::Object(sent)) => sent
            .iter()
            .all(|(name, value)| kept.get(name).is_some_and(|kept| holds(kept, value))),
        (Value::Array(kept), Value::Array(sent)) => {
            let there = |one: &Value| kept.iter().any(|kept| holds(kept, one));
            kept.len() == sent.len() && sent.iter().all(there)
        }
        _ => kept == sent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> Value {
        json!({
            "id": 7,
            "name": "Protect main",
            "target": "branch",
            "enforcement": "active",
            "source_type": "Repository",
            "conditions": { "ref_name": { "include": ["refs/heads/main"], "exclude": [] } },
            "bypass_actors": [
                { "actor_id": 12, "actor_type": "Integration", "bypass_mode": "always" },
                { "actor_id": null, "actor_type": "DeployKey", "bypass_mode": "always" },
            ],
            "rules": [
                { "type": "future_rule", "parameters": { "minutes": 5, "deep": { "er": [1, 2] } } },
                { "type": "pull_request", "parameters": {
                    "required_approving_review_count": 1,
                    "required_review_thread_resolution": false,
                    "allowed_merge_methods": ["squash"],
                    "future_option": "x",
                } },
                { "type": "required_status_checks", "parameters": {
                    "strict_required_status_checks_policy": true,
                    "required_status_checks": [
                        { "context": "build", "integration_id": 15368 }, { "context": "lint" },
                    ],
                } },
            ],
        })
    }

    #[test]
    fn only_what_was_changed_is_different() {
        let set = set();
        let said = read(&set);
        assert_eq!((said.wish.approvals, said.more_exceptions), (1, 2));
        // The unknown rule, and which ways to merge are left.
        assert_eq!(said.others.len(), 2);
        // Nothing changed, nothing to send.
        assert_eq!(change(&set, "Protect main", &said.wish, false), json!({}));

        let mut wish = said.wish.clone();
        wish.approvals = 2;
        let mut wanted = set["rules"].clone();
        wanted[1]["parameters"]["required_approving_review_count"] = json!(2);
        assert_eq!(
            change(&set, "Protect main", &wish, false),
            json!({ "rules": wanted })
        );
    }

    #[test]
    fn a_check_keeps_who_has_to_report_it() {
        let set = set();
        let mut wish = read(&set).wish;
        wish.checks.remove("lint");
        wish.checks.insert("test".to_owned());
        let rules = change(&set, "Protect main", &wish, false)["rules"].clone();
        let options = &rules[2]["parameters"];
        assert_eq!(options["strict_required_status_checks_policy"], true);
        assert_eq!(
            options["required_status_checks"],
            json!([{ "context": "build", "integration_id": 15368 }, { "context": "test" }])
        );
        wish.checks.clear();
        let rules = change(&set, "Protect main", &wish, false)["rules"].clone();
        assert_eq!(rules.as_array().unwrap().len(), 2);
    }

    #[test]
    fn the_exception_of_the_administrators_leaves_the_others_alone() {
        let set = set();
        let wish = read(&set).wish;
        let more = change(&set, "Protect main", &wish, true);
        let actors = more["bypass_actors"].as_array().unwrap();
        assert_eq!(actors.len(), 3);
        assert_eq!(&actors[..2], set["bypass_actors"].as_array().unwrap());
        let changed = with(&set, &more);
        assert!(read(&changed).admins);
        let back = change(&changed, "Protect main", &wish, false);
        assert_eq!(back["bypass_actors"], set["bypass_actors"]);
    }

    #[test]
    fn a_new_one_says_what_was_asked() {
        let wish = Wish {
            approvals: 1,
            pull_request: true,
            conversations: true,
            signatures: true,
            no_merge_commits: true,
            checks: ["build".to_owned()].into(),
            ..Wish::recommended()
        };
        let body = new("Protect main", "main", &wish, true);
        let said = read(&body);
        assert_eq!((&said.wish, said.admins, said.on), (&wish, true, true));
        assert_eq!(said.branches, ["refs/heads/main"]);
        assert!(said.others.is_empty() && said.more_exceptions == 0);
    }

    #[test]
    fn turning_something_off_takes_away_only_that() {
        let set = json!({ "rules": [
            { "type": "deletion" }, { "type": "future_rule" }, { "type": "non_fast_forward" },
        ] });
        let wish = Wish {
            no_deletion: true,
            ..Wish::default()
        };
        assert_eq!(
            change(&set, "", &wish, false),
            json!({ "rules": [{ "type": "deletion" }, { "type": "future_rule" }] })
        );
    }

    #[test]
    fn github_may_add_but_not_leave_out() {
        let sent =
            json!({ "rules": [{ "type": "deletion" }, { "type": "x", "parameters": { "a": 1 } }] });
        let more = json!({ "id": 1, "rules": [
            { "type": "x", "parameters": { "a": 1, "b": false } }, { "type": "deletion" },
        ] });
        assert!(holds(&more, &sent));
        let less = json!({ "rules": [{ "type": "deletion" }] });
        assert!(!holds(&less, &sent));
        let other =
            json!({ "rules": [{ "type": "deletion" }, { "type": "x", "parameters": { "a": 2 } }] });
        assert!(!holds(&other, &sent));
    }
}
