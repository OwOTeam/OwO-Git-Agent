//! Making, changing and deleting rulesets on a stand-in for GitHub.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::{Arc, Mutex};

use common::TestRepo;
use common::hub::{FakeHub, open};
use common::rulesets::Rulesets;
use owo_git_domain::branch_rules::{Warning, Wish};
use owo_git_engine::Result;
use owo_git_engine::workspace::{RulesDone, RulesPlan, RulesPreview, Workspace};
use serde_json::{Value, json};

struct World {
    hub: FakeHub,
    /// What GitHub knows, which somebody else can change as well.
    sets: Arc<Mutex<Rulesets>>,
    workspace: Workspace,
    id: String,
    _folder: tempfile::TempDir,
    _repo: TestRepo,
}

impl World {
    async fn of(sets: Rulesets) -> Self {
        let sets = Arc::new(Mutex::new(sets));
        let known = Arc::clone(&sets);
        let hub =
            FakeHub::start(move |line, body, _| known.lock().unwrap().reply(line, body)).await;
        let repo = TestRepo::new();
        repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        let (folder, workspace, id) = open(&hub, &repo).await;
        World {
            hub,
            sets,
            workspace,
            id,
            _folder: folder,
            _repo: repo,
        }
    }

    async fn look(&self, plan: &RulesPlan) -> Result<RulesPreview> {
        self.workspace.preview_rules(&self.id, "main", plan).await
    }

    async fn save(&self, plan: &RulesPlan, seen: &str) -> Result<RulesDone> {
        self.workspace
            .change_rules(&self.id, "main", plan, seen)
            .await
    }

    async fn both(&self, plan: &RulesPlan) -> (RulesPreview, RulesDone) {
        let shown = self.look(plan).await.unwrap();
        let done = self.save(plan, &shown.seen).await.unwrap();
        (shown, done)
    }

    fn set(&self, id: u64) -> Value {
        self.sets
            .lock()
            .unwrap()
            .sets
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }

    /// Bodies of what was sent to change something.
    fn sent(&self) -> Vec<Value> {
        let mut found = Vec::new();
        for start in ["POST /repos/", "PUT /repos/", "DELETE /repos/"] {
            for text in self.hub.asked(start) {
                let body = text.split_once("\r\n\r\n").unwrap().1;
                found.push(serde_json::from_str(body).unwrap_or_default());
            }
        }
        found
    }
}

/// With rules and options that this program has never heard of.
fn odd() -> Value {
    json!({
        "name": "Keep main safe",
        "enforcement": "active",
        "conditions": { "ref_name": { "include": ["refs/heads/main"], "exclude": [] } },
        "bypass_actors": [{ "actor_id": 12, "actor_type": "Integration", "bypass_mode": "always" }],
        "rules": [
            { "type": "future_rule", "parameters": { "minutes": 5, "deep": { "er": [1, 2] } } },
            { "type": "pull_request", "parameters": {
                "required_approving_review_count": 1,
                "required_review_thread_resolution": false,
                "allowed_merge_methods": ["squash"],
                "require_extra_approval_for_unattributed_changes": false,
                "required_reviewers": [],
                "future_option": "x",
            } },
        ],
    })
}

fn create(wish: Wish) -> RulesPlan {
    RulesPlan::Create {
        name: "Protect main".to_owned(),
        wish,
        admins: false,
    }
}

#[tokio::test]
async fn protects_a_branch_exactly_as_shown() {
    let world = World::of(Rulesets::default()).await;
    let plan = create(Wish::recommended());
    let shown = world.look(&plan).await.unwrap();
    assert!(shown.before.wish.is_empty() && !shown.before.on);
    assert_eq!(
        (&shown.after.wish, shown.after.on),
        (&Wish::recommended(), true)
    );
    assert!(shown.warnings.is_empty() && !shown.nothing);
    // Looking sends nothing.
    assert!(world.sent().is_empty());

    let done = world.save(&plan, &shown.seen).await.unwrap();
    assert!(done.works && done.as_shown);
    let sent = world.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0]["conditions"]["ref_name"]["include"],
        json!(["refs/heads/main"])
    );
    let kinds = sent[0]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| &rule["type"]);
    assert_eq!(kinds.collect::<Vec<_>>(), ["deletion", "non_fast_forward"]);
    let rules = world
        .workspace
        .branch_rules(&world.id, "main")
        .await
        .unwrap();
    assert_eq!((rules.sets.len(), rules.sets[0].id), (1, done.set));

    // Once more under the same name.
    let again = world.look(&plan).await.unwrap();
    let error = world.save(&plan, &again.seen).await.unwrap_err();
    assert_eq!(error.code, "branch_rules_name");
}

#[tokio::test]
async fn what_it_does_not_know_comes_back_word_for_word() {
    let world = World::of(Rulesets::with(7, odd())).await;
    let form = world
        .workspace
        .rules_form(&world.id, "main", Some(7))
        .await
        .unwrap();
    // The unknown rule, and which ways to merge are left.
    assert_eq!((form.others.len(), form.more_exceptions), (2, 1));
    assert_eq!(form.checks.unwrap(), ["build", "lint"]);
    let mut wish = form.wish;
    wish.approvals = 2;
    let plan = RulesPlan::Change {
        set: 7,
        name: form.name,
        wish,
        admins: false,
    };
    let (shown, done) = world.both(&plan).await;
    assert_eq!(
        (shown.before.wish.approvals, shown.after.wish.approvals),
        (1, 2)
    );
    assert!(done.as_shown && done.works);
    let mut wanted = odd()["rules"].clone();
    wanted[1]["parameters"]["required_approving_review_count"] = json!(2);
    assert_eq!(world.sent(), [json!({ "rules": wanted })]);
    assert_eq!(world.set(7)["rules"], wanted);

    // And back, as it was.
    let (_, done) = world
        .both(&RulesPlan::Restore {
            kept: done.kept.unwrap(),
        })
        .await;
    assert!(done.as_shown);
    assert_eq!(world.set(7)["rules"], odd()["rules"]);
    let again = world
        .look(&RulesPlan::Switch { set: 7, on: true })
        .await
        .unwrap();
    assert!(again.nothing);
}

#[tokio::test]
async fn whoever_saves_later_sees_the_new_state_first() {
    let world = World::of(Rulesets::with(7, odd())).await;
    let plan = RulesPlan::Switch { set: 7, on: false };
    let shown = world.look(&plan).await.unwrap();
    // Somebody else, in between.
    let mut other = odd();
    other["name"] = json!("Another name");
    world.sets.lock().unwrap().put(7, other);
    let error = world.save(&plan, &shown.seen).await.unwrap_err();
    assert_eq!(error.code, "branch_rules_changed");
    assert!(world.sent().is_empty());
    let (_, done) = world.both(&plan).await;
    assert!(done.works && done.as_shown);
    assert_eq!(world.sent(), [json!({ "enforcement": "disabled" })]);

    // Deleted in the meantime.
    world.sets.lock().unwrap().sets.clear();
    assert_eq!(
        world.look(&plan).await.unwrap_err().code,
        "branch_rules_changed"
    );
}

#[tokio::test]
async fn nothing_is_saved_that_could_lose_a_part() {
    let edit = RulesPlan::Change {
        set: 7,
        name: "x".to_owned(),
        wish: Wish::recommended(),
        admins: false,
    };
    let delete = RulesPlan::Delete { set: 7 };
    let mut hidden = Rulesets::with(7, odd());
    hidden.hidden = 1;
    let mut club = odd();
    club["source_type"] = json!("Organization");
    club["source"] = json!("club");
    let mut reader = Rulesets::with(7, odd());
    reader.reads_only = true;
    for (sets, code) in [
        (hidden, "branch_rules_incomplete"),
        (Rulesets::with(7, club), "branch_rules_elsewhere"),
        (reader, "branch_rules_no_right"),
    ] {
        let world = World::of(sets).await;
        for plan in [&edit, &delete] {
            assert_eq!(world.look(plan).await.unwrap_err().code, code, "{plan:?}");
            assert_eq!(world.save(plan, "").await.unwrap_err().code, code);
        }
        assert!(world.sent().is_empty(), "{code}");
    }
}

#[tokio::test]
async fn a_deleted_ruleset_can_be_made_again() {
    let world = World::of(Rulesets::with(7, odd())).await;
    let (shown, done) = world.both(&RulesPlan::Delete { set: 7 }).await;
    assert_eq!(shown.others.len(), 2);
    assert!(shown.before.wish.pull_request && shown.after.wish.is_empty());
    assert!(world.set(7).is_null() && done.set.is_none());
    let rules = world
        .workspace
        .branch_rules(&world.id, "main")
        .await
        .unwrap();
    assert_eq!(rules.removed.len(), 1);
    assert_eq!(rules.removed[0].name, "Keep main safe");
    // The stand-in would refuse an unknown rule in a new ruleset, as GitHub does.
    world.sets.lock().unwrap().last = 7;
    let mut known = odd();
    known["rules"] = json!([{ "type": "deletion" }]);
    let kept = done.kept.unwrap();
    let again = RulesPlan::Restore { kept: kept.clone() };
    let shown = world.look(&again).await.unwrap();
    let error = world.save(&again, &shown.seen).await.unwrap_err();
    assert_eq!(error.code, "github_invalid");
    // It is still there for another try.
    let rules = world
        .workspace
        .branch_rules(&world.id, "main")
        .await
        .unwrap();
    assert_eq!(rules.removed[0].key, kept);

    let world = World::of(Rulesets::with(7, known.clone())).await;
    let (_, done) = world.both(&RulesPlan::Delete { set: 7 }).await;
    let (_, back) = world
        .both(&RulesPlan::Restore {
            kept: done.kept.unwrap(),
        })
        .await;
    assert_eq!(back.set, Some(8));
    let set = world.set(8);
    assert_eq!(
        (&set["rules"], &set["bypass_actors"]),
        (&known["rules"], &known["bypass_actors"])
    );
    let rules = world
        .workspace
        .branch_rules(&world.id, "main")
        .await
        .unwrap();
    assert!(rules.removed.is_empty());
    let odd_key = RulesPlan::Restore {
        kept: "../../x".to_owned(),
    };
    assert_eq!(world.look(&odd_key).await.unwrap_err().code, "bad_request");
}

#[tokio::test]
async fn a_broken_connection_is_looked_into_and_nothing_is_sent_twice() {
    let world = World::of(Rulesets::default()).await;
    let breaks = |at, too_early| {
        let mut sets = world.sets.lock().unwrap();
        (sets.breaks_at, sets.too_early) = (Some(at), too_early);
    };
    breaks("POST", false);
    let (_, done) = world.both(&create(Wish::recommended())).await;
    assert!(done.works && done.as_shown);
    let set = done.set.unwrap();
    assert_eq!(world.sent().len(), 1);

    let off = RulesPlan::Switch { set, on: false };
    let shown = world.look(&off).await.unwrap();
    breaks("PUT", true);
    let error = world.save(&off, &shown.seen).await.unwrap_err();
    assert_eq!(error.code, "github_unreachable");
    assert_eq!(world.set(set)["enforcement"], "active");
    breaks("PUT", false);
    assert!(world.save(&off, &shown.seen).await.unwrap().as_shown);
    let on = world.both(&RulesPlan::Switch { set, on: true }).await;
    assert!(on.1.works);

    // It is still there, so there is nothing to make again.
    let delete = RulesPlan::Delete { set };
    let shown = world.look(&delete).await.unwrap();
    breaks("DELETE", true);
    let error = world.save(&delete, &shown.seen).await.unwrap_err();
    assert_eq!(error.code, "github_unreachable");
    let rules = world
        .workspace
        .branch_rules(&world.id, "main")
        .await
        .unwrap();
    assert_eq!((rules.sets.len(), rules.removed.len()), (1, 0));
    breaks("DELETE", false);
    assert!(
        world
            .save(&delete, &shown.seen)
            .await
            .unwrap()
            .kept
            .is_some()
    );
    assert!(world.set(set).is_null());
}

#[tokio::test]
async fn warns_and_says_if_github_does_not_follow() {
    let mut sets = Rulesets::default();
    (sets.people, sets.idle) = (1, true);
    let world = World::of(sets).await;
    let strict = Wish {
        pull_request: true,
        approvals: 1,
        signatures: true,
        checks: ["build", "typo"].map(str::to_owned).into(),
        ..Wish::recommended()
    };
    let (shown, done) = world.both(&create(strict)).await;
    let names = vec!["typo".to_owned()];
    assert_eq!(
        shown.warnings,
        [
            Warning::Alone { approvals: 1 },
            Warning::Unsigned,
            Warning::NeverRan { names },
            Warning::Private
        ]
    );
    assert!(done.as_shown && !done.works);
    let nothing = create(Wish::default());
    assert_eq!(world.look(&nothing).await.unwrap_err().code, "bad_request");
    // Nor can a ruleset lose its last rule. Rules that stay as they are count.
    let mut known = odd();
    known["rules"] = json!([{ "type": "deletion" }]);
    for (set, fine) in [(known, false), (odd(), true)] {
        let world = World::of(Rulesets::with(7, set)).await;
        let nothing_left = RulesPlan::Change {
            set: 7,
            name: "Keep main safe".to_owned(),
            wish: Wish::default(),
            admins: false,
        };
        assert_eq!(world.look(&nothing_left).await.is_ok(), fine);
    }
}
