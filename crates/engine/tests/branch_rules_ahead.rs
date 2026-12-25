//! Before a push, the user hears whether GitHub will stop it, and afterwards
//! which rule it was. A small local server takes the place of GitHub.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::TestRepo;
use common::hub::{FakeHub, answer, not_found, open};
use owo_git_domain::branch_rules::{Demand, Obstacle, PullRequest, Verdict};
use owo_git_engine::git::PushMode;
use owo_git_engine::workspace::{Forecast, Told, Workspace};
use serde_json::{Value, json};

/// The address is one on GitHub, but pushes go to a folder next to it.
fn on_github() -> TestRepo {
    let repo = TestRepo::new();
    let remote = repo.path.with_file_name("hosted.git");
    let remote = remote.to_str().unwrap();
    repo.git(&["clone", "-q", "--bare", ".", remote]);
    let address = "git@github.com:ann/demo.git";
    repo.git(&["remote", "add", "origin", address]);
    let instead = format!("url.{remote}.pushInsteadOf");
    repo.git(&["config", &instead, address]);
    let main = "main:refs/remotes/origin/main";
    repo.git(&["fetch", "-q", remote, main]);
    repo.git(&["branch", "-q", "--set-upstream-to=origin/main", "main"]);
    repo
}

/// `kinds` apply to `main` and to every branch that begins with `release/`.
async fn hub(kinds: &[&str], bypass: &'static str) -> FakeHub {
    let rules = kinds.iter().map(|kind| {
        let parameters = match *kind {
            "pull_request" => json!({ "required_approving_review_count": 1 }),
            "required_status_checks" => {
                json!({ "required_status_checks": [{ "context": "build" }, { "context": "test" }] })
            }
            _ => Value::Null,
        };
        json!({ "type": kind, "ruleset_id": 7, "ruleset_source_type": "Repository",
            "ruleset_source": "ann/demo", "parameters": parameters })
    });
    let rules = Value::Array(rules.collect());
    FakeHub::start(move |line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "GET /repos/ann/demo" => answer(200, json!({ "private": false })),
        "GET /repos/ann/demo/rules/branches/main?per_page=100&page=1"
        | "GET /repos/ann/demo/rules/branches/release%2F1?per_page=100&page=1" => {
            answer(200, rules.clone())
        }
        "GET /repos/ann/demo/rulesets/7" => answer(
            200,
            json!({ "name": "Keep main", "current_user_can_bypass": bypass }),
        ),
        "GET /repos/ann/demo/branches/main" => answer(200, json!({ "protected": true })),
        "POST /graphql" => answer(
            200,
            json!({ "data": { "repository": { "viewerCanAdminister": false, "ref": null,
                "pullRequest": pull() } } }),
        ),
        line if line.contains("/rules/branches/") => answer(200, json!([])),
        _ => not_found(),
    })
    .await
}

fn pull() -> Value {
    let check = |name: &str, conclusion: &str| {
        json!({ "__typename": "CheckRun", "name": name, "status": "COMPLETED",
            "conclusion": conclusion, "checkSuite": { "workflowRun": {
                "databaseId": 1, "workflow": { "name": "CI" } } } })
    };
    let checks = [check("build", "SUCCESS"), check("test", "FAILURE")];
    json!({ "number": 12, "state": "OPEN", "headRefName": "topic", "baseRefName": "main",
        "reviewDecision": "REVIEW_REQUIRED", "mergeStateStatus": "BLOCKED",
        "commits": { "nodes": [{ "commit": { "statusCheckRollup": {
            "state": "FAILURE", "contexts": { "nodes": checks } } } }] } })
}

async fn look(workspace: &Workspace, id: &str, plan: Value) -> Forecast {
    let plan = serde_json::from_value(plan).unwrap();
    workspace.forecast(id, &plan).await.unwrap()
}

fn push(mode: &str) -> Value {
    json!({ "does": "push", "mode": mode })
}

fn short(obstacles: &[Obstacle]) -> Vec<(Verdict, Demand)> {
    let each = obstacles.iter();
    each.map(|one| (one.verdict, one.rule.demand.clone()))
        .collect()
}

#[tokio::test]
async fn a_forced_push_names_the_rule_that_stops_it() {
    let repo = on_github();
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    repo.git(&["push", "-q", "origin", "main"]);
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    repo.write("a.txt", "2\n");
    repo.commit("feat: one, but better");
    let hub = hub(&["non_fast_forward", "deletion"], "never").await;
    let (_folder, workspace, id) = open(&hub, &repo).await;

    let found = look(&workspace, &id, push("force_with_lease")).await;
    assert!(found.rehearsal.is_some());
    assert_eq!(found.to.unwrap().public, Some(true));
    let rules = found.rules.unwrap();
    assert_eq!((rules.branch.as_str(), rules.told), ("main", Told::All));
    let expected = [(Verdict::Blocked, Demand::NoForcePush)];
    assert_eq!(short(&rules.obstacles), expected);
    assert_eq!(rules.obstacles[0].set, "Keep main");
    let page = "https://github.com/ann/demo/rules/7";
    assert_eq!(rules.obstacles[0].page, page);
}

#[tokio::test]
async fn looks_at_the_commits_that_are_pushed() {
    let repo = on_github();
    let kinds = ["required_linear_history", "required_signatures"];
    let hub = hub(&kinds, "never").await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let found = look(&workspace, &id, push("normal")).await.rules.unwrap();
    let unsigned = (Verdict::Blocked, Demand::Signatures);
    assert_eq!(short(&found.obstacles), std::slice::from_ref(&unsigned));

    repo.git(&["switch", "-q", "-c", "side", "HEAD~1"]);
    repo.write("b.txt", "1\n");
    repo.commit("feat: side");
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["merge", "-q", "--no-edit", "side"]);
    let found = look(&workspace, &id, push("normal")).await.rules.unwrap();
    let merges = (Verdict::Blocked, Demand::NoMergeCommits);
    assert_eq!(short(&found.obstacles), [merges, unsigned]);
}

#[tokio::test]
async fn new_branches_and_deleted_ones() {
    let repo = on_github();
    let hub = hub(&["creation", "deletion", "update"], "never").await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.git(&["switch", "-q", "-c", "release/1"]);
    let found = look(&workspace, &id, push("normal")).await.rules.unwrap();
    assert_eq!(found.branch, "release/1");
    let expected = [(Verdict::Blocked, Demand::NoCreation)];
    assert_eq!(short(&found.obstacles), expected);

    let delete = json!({ "does": "delete_remote_branch", "name": "origin/main" });
    // The folder has `main` in use, so Git itself would refuse.
    let there = repo.path.with_file_name("hosted.git");
    let there = there.to_str().unwrap();
    let refs = ["--git-dir", there, "symbolic-ref", "HEAD", "refs/heads/x"];
    repo.git(&refs);
    let found = look(&workspace, &id, delete).await;
    // The line about the target stays as short as it was.
    assert_eq!(found.to.unwrap().branch, None);
    let expected = [(Verdict::Blocked, Demand::NoDeletion)];
    assert_eq!(short(&found.rules.unwrap().obstacles), expected);

    // Without rules there is nothing to say.
    repo.git(&["switch", "-q", "-c", "topic"]);
    let found = look(&workspace, &id, push("normal")).await.rules.unwrap();
    assert_eq!((found.told, found.obstacles), (Told::All, vec![]));
}

#[tokio::test]
async fn an_exception_is_told() {
    let repo = on_github();
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let kinds = ["pull_request", "required_status_checks"];
    let hub = hub(&kinds, "always").await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = look(&workspace, &id, push("normal")).await.rules.unwrap();
    let verdicts: Vec<_> = found.obstacles.iter().map(|one| one.verdict).collect();
    assert_eq!(verdicts, [Verdict::Excepted]);
}

#[tokio::test]
async fn a_push_does_not_wait_long_for_github() {
    let repo = on_github();
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let hub = hub(&[], "never").await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    // Takes connections, but never says a word.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", silent.local_addr().unwrap());
    let workspace = workspace.with_github(&address, None);
    let started = Instant::now();
    let found = look(&workspace, &id, push("normal")).await;
    assert!(started.elapsed() < Duration::from_secs(8));
    assert!(found.rehearsal.is_some());
    assert_eq!(found.rules.unwrap().told, Told::Nothing);
}

#[tokio::test]
async fn a_plan_without_rules_is_not_a_failure() {
    let repo = on_github();
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "POST /graphql" => answer(200, json!({ "data": { "repository": { "ref": null } } })),
        "GET /repos/ann/demo/branches/main" => answer(200, json!({ "protected": false })),
        _ => answer(
            403,
            json!({ "message": "Upgrade to GitHub Pro or make this repository public." }),
        ),
    })
    .await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = look(&workspace, &id, push("normal")).await.rules.unwrap();
    assert_eq!((found.told, found.obstacles), (Told::All, vec![]));
}

#[tokio::test]
async fn a_merge_here_is_free_but_the_push_after_it_is_not() {
    let repo = on_github();
    let kinds = ["non_fast_forward", "required_linear_history"];
    let hub = hub(&kinds, "never").await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.git(&["switch", "-q", "-c", "topic", "HEAD"]);
    repo.write("topic.txt", "1\n");
    repo.commit("feat: topic");
    repo.git(&["switch", "-q", "main"]);
    let after = async || workspace.rules_after(&id, "topic").await.unwrap().unwrap();
    // Only moves forward: no merge commit, and nothing is rewritten.
    let found = after().await;
    assert!(found.merge.is_empty() && found.rebase.is_empty());

    repo.write("main.txt", "1\n");
    repo.commit("feat: main");
    repo.git(&["push", "-q", "origin", "main"]);
    let found = after().await;
    let merges = [(Verdict::Blocked, Demand::NoMergeCommits)];
    assert_eq!(short(&found.merge), merges);
    // The commit that is on GitHub already would be written again.
    let force = [(Verdict::Blocked, Demand::NoForcePush)];
    assert_eq!(short(&found.rebase), force);

    // This branch is not there, so there is no push to speak of.
    repo.git(&["switch", "-q", "topic"]);
    assert_eq!(workspace.rules_after(&id, "main").await.unwrap(), None);
}

#[tokio::test]
async fn a_blocked_pull_request_says_what_is_missing() {
    let kinds = ["pull_request", "required_status_checks", "deletion"];
    let hub = hub(&kinds, "pull_requests_only").await;
    let (_folder, workspace, id) = open(&hub, &on_github()).await;
    let found = workspace.rules_of_pull(&id, 12).await.unwrap();
    assert_eq!((found.branch.as_str(), found.told), ("main", Told::All));
    let wanted = PullRequest {
        approvals: 1,
        ..PullRequest::default()
    };
    // What has passed is not in the way any more.
    let checks = Demand::Checks {
        names: vec!["test".to_owned()],
        up_to_date: false,
        not_for_new: false,
    };
    assert_eq!(
        short(&found.obstacles),
        [
            (Verdict::Excepted, Demand::PullRequest(wanted)),
            (Verdict::Excepted, checks)
        ]
    );
}

/// A remote that answers a push as GitHub does.
fn refuses(repo: &TestRepo, words: &str) {
    let hook = repo.path.with_file_name("hosted.git/hooks/pre-receive");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    let script = format!("#!/bin/sh\ncat >&2 <<'END'\n{words}\nEND\nexit 1\n");
    std::fs::write(&hook, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[tokio::test]
async fn a_refused_push_says_which_rule_it_was() {
    let repo = on_github();
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let hub = hub(&[], "never").await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let refused = async |words: &str| {
        refuses(&repo, words);
        let done = workspace.push(&id, PushMode::Normal, &[], None).await;
        let error = done.unwrap_err();
        (error.code, error.detail)
    };
    let rulesets = "error: GH013: Repository rule violations found for refs/heads/main.\n\
        Review all repository rules at https://github.com/ann/demo/rules\n\n\
        - Changes must be made through a pull request.\n";
    let reason = "Changes must be made through a pull request.".to_owned();
    assert_eq!(refused(rulesets).await, ("git_push_rules", reason));

    let older = "error: GH006: Protected branch update failed for refs/heads/main.\n\
        error: Required status check \"build\" is expected.";
    let reason = "Required status check \"build\" is expected.".to_owned();
    assert_eq!(refused(older).await, ("git_push_rules", reason));

    let secret = "error: GH013: Repository rule violations found for refs/heads/main.\n\n\
        - GITHUB PUSH PROTECTION\n    - Push cannot contain secrets\n       path: a.txt:1\n";
    let (code, words) = refused(secret).await;
    assert_eq!(code, "git_push_secrets");
    assert!(words.contains("path: a.txt:1"), "{words}");

    assert_eq!(refused("Not today").await.0, "git_push_refused");
}
