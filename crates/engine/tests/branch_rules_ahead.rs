//! Before a push, the user hears whether GitHub will stop it, and afterwards
//! which rule it was. A small local server takes the place of GitHub.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::TestRepo;
use common::hosted::{Site, ahead, look, on_github, push, short};
use common::hub::{FakeHub, answer, open};
use owo_git_domain::branch_rules::{Demand, Reviews, Verdict};
use owo_git_engine::git::PushMode;
use owo_git_engine::workspace::Told;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

fn site(kinds: &'static str) -> Site {
    Site::with(&[("ann/demo/main", kinds), ("ann/demo/release/1", kinds)])
}

/// Two are needed, and those responsible for the files. One has agreed.
fn pull() -> Value {
    let check = |name: &str, conclusion: &str| {
        json!({ "__typename": "CheckRun", "name": name, "status": "COMPLETED",
            "conclusion": conclusion, "checkSuite": { "workflowRun": {
                "databaseId": 1, "workflow": { "name": "CI" } } } })
    };
    let checks = [check("build", "SUCCESS"), check("test", "FAILURE")];
    json!({ "number": 12, "state": "OPEN", "headRefName": "topic", "baseRefName": "main",
        "reviewDecision": "REVIEW_REQUIRED", "mergeStateStatus": "BLOCKED",
        "latestOpinionatedReviews": { "nodes": [
            { "state": "APPROVED" }, { "state": "DISMISSED" }] },
        "commits": { "nodes": [{ "commit": { "statusCheckRollup": {
            "state": "FAILURE", "contexts": { "nodes": checks } } } }] } })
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
    let hub = site("non_fast_forward deletion").start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;

    let found = look(&workspace, &id, push("force_with_lease")).await;
    assert!(found.rehearsal.is_some());
    assert_eq!(found.to[0].public, Some(true));
    let rules = &found.to[0].rules[0];
    assert_eq!((rules.branch.as_str(), rules.told), ("main", Told::All));
    let expected = [(Verdict::Blocked, Demand::NoForcePush)];
    assert_eq!(short(&rules.obstacles), expected);
    assert_eq!(rules.obstacles[0].set, "Keep it");
    let page = "https://github.com/ann/demo/settings/rules/7";
    assert_eq!(rules.obstacles[0].page, page);
}

#[tokio::test]
async fn looks_at_the_commits_that_are_pushed() {
    let repo = on_github();
    let hub = site("required_linear_history required_signatures")
        .start()
        .await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let found = ahead(&workspace, &id, push("normal")).await;
    let unsigned = (Verdict::Blocked, Demand::Signatures);
    assert_eq!(short(&found.obstacles), std::slice::from_ref(&unsigned));

    repo.git(&["switch", "-q", "-c", "side", "HEAD~1"]);
    repo.write("b.txt", "1\n");
    repo.commit("feat: side");
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["merge", "-q", "--no-edit", "side"]);
    let found = ahead(&workspace, &id, push("normal")).await;
    let merges = (Verdict::Blocked, Demand::NoMergeCommits);
    assert_eq!(short(&found.obstacles), [merges, unsigned]);
}

#[tokio::test]
async fn new_branches_and_deleted_ones() {
    let repo = on_github();
    let hub = site("creation deletion update").start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.git(&["switch", "-q", "-c", "release/1"]);
    let found = ahead(&workspace, &id, push("normal")).await;
    assert_eq!(found.branch, "release/1");
    let expected = [(Verdict::Blocked, Demand::NoCreation)];
    assert_eq!(short(&found.obstacles), expected);

    let delete = json!({ "does": "delete_remote_branch", "name": "origin/main" });
    let found = look(&workspace, &id, delete).await;
    // It gets nothing new.
    assert!(found.to[0].branches.is_empty());
    let expected = [(Verdict::Blocked, Demand::NoDeletion)];
    assert_eq!(short(&found.to[0].rules[0].obstacles), expected);

    // Without rules there is nothing to say.
    repo.git(&["switch", "-q", "-c", "topic"]);
    let found = ahead(&workspace, &id, push("normal")).await;
    assert_eq!((found.told, found.obstacles), (Told::All, vec![]));
}

#[tokio::test]
async fn an_exception_is_told() {
    let repo = on_github();
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let site = Site {
        bypass: "always",
        ..site("pull_request required_status_checks")
    };
    let hub = site.start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = ahead(&workspace, &id, push("normal")).await;
    let verdicts: Vec<_> = found.obstacles.iter().map(|one| one.verdict).collect();
    assert_eq!(verdicts, [Verdict::Excepted]);
}

/// Takes connections, but never says a word. Tells for each one whether it was
/// given up in time. The clock is the one the program uses, so both are late on
/// a busy computer, and there is some time left for the news to arrive.
async fn silent() -> (String, UnboundedReceiver<bool>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (tell, told) = unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let tell = tell.clone();
            tokio::spawn(async move {
                let mut given_up = tokio::spawn(async move {
                    let mut buffer = [0; 8192];
                    while matches!(socket.read(&mut buffer).await, Ok(1..)) {}
                });
                let late = Duration::from_millis(5500);
                let in_time = match tokio::time::timeout(late, &mut given_up).await {
                    Ok(_) => true,
                    Err(_) => {
                        let rest = Duration::from_millis(500);
                        tokio::time::timeout(rest, given_up).await.is_ok()
                    }
                };
                let _ = tell.send(in_time);
            });
        }
    });
    (address, told)
}

#[tokio::test]
async fn a_push_does_not_wait_long_for_github() {
    let repo = on_github();
    repo.write("a.txt", "1\n");
    repo.commit("feat: one");
    let hub = Site::with(&[]).start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let (address, mut told) = silent().await;
    let workspace = workspace.with_github(&address, None);
    let found = look(&workspace, &id, push("normal")).await;
    assert!(found.rehearsal.is_some());
    assert_eq!(found.to[0].rules[0].told, Told::Nothing);
    // The repository, and at least one question about its rules.
    for _ in 0..2 {
        assert_eq!(told.recv().await, Some(true), "4 seconds were promised");
    }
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
    let found = ahead(&workspace, &id, push("normal")).await;
    assert_eq!((found.told, found.obstacles), (Told::All, vec![]));
}

#[tokio::test]
async fn a_merge_here_is_free_but_the_push_after_it_is_not() {
    let repo = on_github();
    let hub = site("non_fast_forward required_linear_history")
        .start()
        .await;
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

    // Nothing is demanded of this branch, which is not there yet.
    repo.git(&["switch", "-q", "topic"]);
    let found = workspace.rules_after(&id, "main").await.unwrap().unwrap();
    assert_eq!((found.branch.as_str(), found.told), ("topic", Told::All));
    assert!(found.merge.is_empty() && found.rebase.is_empty());
    // Somewhere else than on GitHub.
    repo.git(&["remote", "set-url", "--push", "origin", "/somewhere"]);
    assert_eq!(workspace.rules_after(&id, "main").await.unwrap(), None);
}

#[tokio::test]
async fn a_blocked_pull_request_says_what_is_missing() {
    let site = Site {
        pull: pull(),
        ..site("pull_request required_status_checks deletion")
    };
    let hub = site.start().await;
    let repo = on_github();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = workspace.rules_of_pull(&id, 12).await.unwrap();
    assert_eq!((found.branch.as_str(), found.told), ("main", Told::All));
    // Only what is not there yet.
    let one_more = Reviews {
        approvals: 1,
        ..Reviews::default()
    };
    let checks = Demand::Checks {
        names: vec!["test".to_owned()],
        up_to_date: false,
        not_for_new: false,
    };
    // Who has agreed is not read, so this could be there.
    let responsible = Reviews {
        code_owners: true,
        ..Reviews::default()
    };
    assert_eq!(
        short(&found.obstacles),
        [
            (Verdict::Blocked, Demand::Reviews(one_more)),
            (Verdict::Blocked, checks),
            (Verdict::Maybe, Demand::Reviews(responsible)),
        ]
    );
    // An approval only counts from those who may write.
    let asked = hub.asked("POST /graphql");
    assert!(asked.iter().any(|text| text.contains("writersOnly: true")));
}

/// A remote that answers a push as GitHub does.
fn refuses(repo: &TestRepo, words: &str) {
    let hook = repo
        .path
        .with_file_name("hosted/ann/demo.git/hooks/pre-receive");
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
    let hub = Site::with(&[]).start().await;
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
