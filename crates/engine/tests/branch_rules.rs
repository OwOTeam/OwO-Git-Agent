//! What GitHub demands of a branch, with a small local server instead of
//! GitHub: both kinds of protection, and accounts that may not see everything.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::hub::{Answer, FakeHub, answer, not_found, open};
use owo_git_domain::branch_rules::{Demand, Exception, Origin, PullRequest, RuleSet};
use owo_git_engine::github::Rest;
use owo_git_engine::workspace::Sight;
use serde_json::{Value, json};

fn on_github() -> TestRepo {
    let repo = TestRepo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
    repo
}

/// What one repository says about the branch `main`.
#[derive(Clone)]
struct Shop {
    rules: Value,
    sets: Value,
    set: Value,
    protected: bool,
    /// `ref` of the answer to the question about the older protection.
    older: Value,
    administrator: bool,
}

impl Default for Shop {
    fn default() -> Self {
        Shop {
            rules: json!([]),
            sets: json!([]),
            set: Value::Null,
            protected: false,
            older: json!({ "branchProtectionRule": null, "refUpdateRule": null }),
            administrator: true,
        }
    }
}

impl Shop {
    fn reply(&self, line: &str) -> Answer {
        match line {
            "GET /user" => answer(200, json!({ "login": "ann" })),
            "GET /repos/ann/demo/rules/branches/main?per_page=100&page=1" => {
                answer(200, self.rules.clone())
            }
            "GET /repos/ann/demo/rulesets?targets=branch&per_page=100&page=1" => {
                answer(200, self.sets.clone())
            }
            "GET /repos/ann/demo/rulesets/7" if self.set.is_object() => {
                answer(200, self.set.clone())
            }
            "GET /repos/ann/demo/branches/main" => {
                answer(200, json!({ "name": "main", "protected": self.protected }))
            }
            "POST /graphql" => answer(
                200,
                json!({ "data": { "repository": {
                    "viewerCanAdminister": self.administrator, "ref": self.older } } }),
            ),
            _ => not_found(),
        }
    }
}

fn rule(kind: &str) -> Value {
    json!({ "type": kind, "ruleset_source_type": "Repository",
        "ruleset_source": "ann/demo", "ruleset_id": 7 })
}

fn demands(set: &RuleSet) -> Vec<Demand> {
    set.rules.iter().map(|rule| rule.demand.clone()).collect()
}

async fn look(shop: Shop) -> owo_git_engine::workspace::BranchRules {
    let hub = FakeHub::start(move |line, _, _| shop.reply(line)).await;
    let repo = on_github();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = workspace.branch_rules(&id, "main").await.unwrap();
    let changes = ["PUT", "PATCH", "DELETE", "POST /repos"];
    assert!(changes.iter().all(|start| hub.asked(start).is_empty()));
    found
}

#[tokio::test]
async fn without_protection_there_is_nothing() {
    let found = look(Shop::default()).await;
    assert!(found.sets.is_empty() && found.resting.is_empty() && found.manages);
    assert_eq!((found.older.sight, found.older.set), (Sight::None, None));
    let rules = "https://github.com/ann/demo/settings/rules";
    assert_eq!(found.pages.rulesets, rules);
}

fn older_rule() -> Value {
    json!({ "branchProtectionRule": {
        "pattern": "ma*", "isAdminEnforced": false, "allowsForcePushes": false,
        "allowsDeletions": true, "requiresApprovingReviews": true,
        "requiredApprovingReviewCount": 2, "dismissesStaleReviews": true,
        "requiresStatusChecks": true, "requiredStatusCheckContexts": ["build"],
        "requiresDeployments": true, "requiredDeploymentEnvironments": ["test"],
        "bypassPullRequestAllowances": { "totalCount": 0 },
        "bypassForcePushAllowances": { "totalCount": 0 },
    }, "refUpdateRule": null })
}

#[tokio::test]
async fn the_older_protection_alone() {
    let found = look(Shop {
        protected: true,
        older: older_rule(),
        ..Shop::default()
    })
    .await;
    assert!(found.sets.is_empty());
    assert_eq!(found.older.sight, Sight::All);
    let set = found.older.set.unwrap();
    assert_eq!((set.origin, set.name.as_str()), (Origin::Older, "ma*"));
    let page = "https://github.com/ann/demo/settings/branches";
    assert_eq!(set.page, page);
    let wanted = PullRequest {
        approvals: 2,
        again: true,
        ..PullRequest::default()
    };
    let checks = Demand::Checks {
        names: vec!["build".to_owned()],
        up_to_date: false,
        not_for_new: false,
    };
    let places = vec!["test".to_owned()];
    assert_eq!(
        demands(&set),
        [
            Demand::NoForcePush,
            Demand::PullRequest(wanted),
            checks,
            Demand::Deployments { places }
        ]
    );
    let exceptions: Vec<_> = set.rules.iter().map(|rule| rule.exception).collect();
    use Exception::{Always, Unknown};
    assert_eq!(exceptions, [Unknown, Always, Always, Always]);
}

fn with_rulesets() -> Shop {
    let mut foreign = rule("required_signatures");
    foreign["ruleset_source_type"] = json!("Organization");
    foreign["ruleset_source"] = json!("owoteam");
    foreign["ruleset_id"] = json!(9);
    Shop {
        rules: json!([rule("non_fast_forward"), foreign, rule("future_rule")]),
        sets: json!([
            { "id": 7, "name": "Keep main", "target": "branch", "enforcement": "active",
              "source_type": "Repository", "source": "ann/demo" },
            { "id": 8, "name": "Old idea", "target": "branch", "enforcement": "disabled",
              "source_type": "Repository", "source": "ann/demo",
              "_links": { "html": { "href": "https://github.com/ann/demo/rules/8" } } },
            { "id": 10, "name": "Trial", "target": "branch", "enforcement": "evaluate",
              "source_type": "Organization", "source": "owoteam" },
            { "id": 11, "name": "Tags", "target": "tag", "enforcement": "disabled" },
        ]),
        set: json!({ "id": 7, "name": "Keep main", "current_user_can_bypass": "never",
            "_links": { "html": { "href": "https://github.com/ann/demo/rules/7" } } }),
        protected: true,
        ..Shop::default()
    }
}

#[tokio::test]
async fn rulesets_alone_also_those_that_rest_and_what_nobody_knows() {
    let found = look(with_rulesets()).await;
    assert_eq!(found.older.sight, Sight::None);
    let [own, foreign] = &found.sets[..] else {
        panic!("{:?}", found.sets);
    };
    let name = "future_rule".to_owned();
    assert_eq!(
        demands(own),
        [Demand::NoForcePush, Demand::Unknown { name }]
    );
    assert_eq!(own.name, "Keep main");
    assert!(
        own.rules
            .iter()
            .all(|rule| rule.exception == Exception::Never)
    );
    let page = "https://github.com/ann/demo/settings/rules/7";
    assert_eq!(own.page, page);

    // Its own page could not be read, so the number has to do.
    assert_eq!(
        (foreign.origin, foreign.name.as_str()),
        (Origin::Organization, "#9")
    );
    assert_eq!(foreign.owner, "owoteam");
    assert_eq!(foreign.rules[0].exception, Exception::Unknown);

    let resting: Vec<_> = found
        .resting
        .iter()
        .map(|set| (set.name.as_str(), set.rest))
        .collect();
    assert_eq!(resting, [("Old idea", Rest::Off), ("Trial", Rest::Trial)]);
}

#[tokio::test]
async fn both_kinds_for_an_account_that_manages_nothing() {
    let found = look(Shop {
        administrator: false,
        older: json!({ "branchProtectionRule": null, "refUpdateRule": {
            "pattern": "main", "allowsForcePushes": false, "allowsDeletions": false,
            "requiredApprovingReviewCount": 1, "requiredStatusCheckContexts": [],
            "viewerCanPush": true } }),
        ..with_rulesets()
    })
    .await;
    assert!(!found.manages);
    assert_eq!(found.sets.len(), 2);
    // A page that can be read, not one that is refused.
    assert_eq!(found.sets[0].page, "https://github.com/ann/demo/rules/7");
    assert_eq!(found.pages.rulesets, "https://github.com/ann/demo/rules");
    assert_eq!(found.older.sight, Sight::Part);
    let set = found.older.set.unwrap();
    let wanted = PullRequest {
        approvals: 1,
        ..PullRequest::default()
    };
    let all = [
        Demand::NoForcePush,
        Demand::NoDeletion,
        Demand::PullRequest(wanted),
    ];
    assert_eq!(demands(&set), all);
    // GitHub does not say whether it left out what the account may do anyway.
    let mut exceptions = set.rules.iter().map(|rule| rule.exception);
    assert!(exceptions.all(|exception| exception == Exception::Unknown));
}

#[tokio::test]
async fn what_is_kept_back_is_not_called_unprotected() {
    let found = look(Shop {
        administrator: false,
        protected: true,
        ..Shop::default()
    })
    .await;
    assert_eq!((found.older.sight, found.older.set), (Sight::Hidden, None));
}

#[tokio::test]
async fn a_plan_without_rules_is_named() {
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "POST /graphql" => answer(200, json!({ "data": { "repository": { "ref": null } } })),
        "GET /repos/ann/demo/branches/main" => answer(200, json!({ "protected": false })),
        _ => {
            let why =
                "Upgrade to GitHub Pro or make this repository public to enable this feature.";
            answer(403, json!({ "message": why }))
        }
    })
    .await;
    let repo = on_github();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let error = workspace.branch_rules(&id, "main").await.unwrap_err();
    assert_eq!(error.code, "branch_rules_plan");
    let error = workspace.protected_branches(&id).await.unwrap_err();
    assert_eq!(error.code, "branch_rules_plan");
}

#[tokio::test]
async fn long_lists_and_names_with_a_slash() {
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "GET /repos/ann/demo/branches?protected=true&per_page=100&page=1" => {
            let names = (0..100).map(|index| json!({ "name": format!("release/{index}") }));
            answer(200, Value::Array(names.collect()))
        }
        "GET /repos/ann/demo/branches?protected=true&per_page=100&page=2" => {
            answer(200, json!([{ "name": "main" }]))
        }
        "GET /repos/ann/demo/rules/branches/release%2F1?per_page=100&page=1" => {
            let many = (0..100).map(|index| rule(&format!("rule_{index}")));
            answer(200, Value::Array(many.collect()))
        }
        "GET /repos/ann/demo/rules/branches/release%2F1?per_page=100&page=2" => {
            answer(200, json!([rule("deletion")]))
        }
        "GET /repos/ann/demo/rulesets?targets=branch&per_page=100&page=1" => answer(200, json!([])),
        "GET /repos/ann/demo/branches/release%2F1" => answer(200, json!({ "protected": true })),
        "POST /graphql" => answer(403, json!({ "message": "Resource not accessible" })),
        _ => not_found(),
    })
    .await;
    let repo = on_github();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let all = workspace.protected_branches(&id).await.unwrap();
    assert_eq!((all.branches.len(), all.more), (101, false));
    assert_eq!(all.remote, "origin");

    let found = workspace.branch_rules(&id, "release/1").await.unwrap();
    assert_eq!(found.sets[0].rules.len(), 101);
    assert_eq!(found.sets[0].rules[100].demand, Demand::NoDeletion);
    // The account may not even ask about the older protection.
    assert_eq!(found.older.sight, Sight::Hidden);
}

#[tokio::test]
async fn a_folder_that_is_gone_is_not_called_a_project_without_github() {
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        _ => not_found(),
    })
    .await;
    let repo = on_github();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    drop(repo);
    let error = workspace.branch_rules(&id, "main").await.unwrap_err();
    assert_eq!(error.code, "folder_missing");
}
