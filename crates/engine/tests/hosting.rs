//! Repositories, runs, releases, issues and pull requests, with a small local
//! server instead of GitHub.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::hub::{Answer, FakeHub, answer};
use owo_git_domain::workflow::LogKind;
use owo_git_engine::git::PushMode;
use owo_git_engine::github::{
    Body, IssueState, ListState, Merge, MergeMethod, MergeState, NewPull, NewRepository, PullState,
    ReleaseText, Review, RunState, Verb,
};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewRemote, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;

async fn open(hub: &FakeHub, repo: &TestRepo) -> (TempDir, Workspace, String) {
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_github(&hub.url, None);
    workspace.save_github_token("good").await.unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    (folder, workspace, id)
}

fn on_github() -> TestRepo {
    let repo = TestRepo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
    repo
}

fn not_found() -> Answer {
    answer(404, json!({ "message": "Not Found" }))
}

fn new_remote(owner: &str, name: &str) -> NewRemote {
    NewRemote {
        repository: NewRepository {
            owner: owner.to_owned(),
            name: name.to_owned(),
            description: "Demo".to_owned(),
            private: true,
        },
        ssh: false,
        push: true,
    }
}

#[tokio::test]
async fn a_new_repository_gets_the_commits() {
    let repo = TestRepo::new();
    let bare = repo.path.with_file_name("hosted.git");
    repo.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    let address = bare.to_str().unwrap().to_owned();
    let hub = FakeHub::start(move |line, body, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "GET /user/orgs?per_page=100" => answer(200, json!([{ "login": "club" }])),
        "POST /orgs/club/repos" if body.contains("taken") => answer(
            422,
            json!({
                "message": "Repository creation failed.",
                "errors": [{ "message": "name already exists on this account" }],
            }),
        ),
        "POST /orgs/club/repos" => answer(
            201,
            json!({ "html_url": "https://github.com/club/demo", "clone_url": address }),
        ),
        _ => not_found(),
    })
    .await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let owners = workspace.github_client().await.unwrap().owners().await;
    let owners: Vec<_> = owners.unwrap().into_iter().map(|one| one.login).collect();
    assert_eq!(owners, ["ann", "club"]);

    let error = workspace.publish(&id, &new_remote("club", "taken")).await;
    assert_eq!(error.unwrap_err().code, "github_name_taken");
    let error = workspace.publish(&id, &new_remote("club", "a b")).await;
    assert_eq!(
        error.unwrap_err().code,
        "github_invalid",
        "not renamed silently"
    );
    let done = workspace.publish(&id, &new_remote("club", "demo")).await;
    let done = done.unwrap();
    assert!(done.pushed && done.error.is_none(), "{done:?}");
    assert_eq!(done.url, "https://github.com/club/demo");
    assert_eq!(repo.git(&["rev-parse", "origin/main"]), repo.head());
    let sent = &hub.asked("POST /orgs/club/repos")[1];
    assert!(sent.contains("\"private\":true"), "{sent}");

    let other = "https://ann:secret@gitlab.com/ann/demo.git";
    repo.git(&["remote", "set-url", "origin", other]);
    let error = workspace.on_github(&id).await.err().unwrap();
    assert_eq!(error.code, "not_on_github");
    assert_eq!(error.detail, "gitlab.com", "without the password");

    // Refused before GitHub is asked, so nothing empty is left there.
    let again = workspace.publish(&id, &new_remote("club", "more")).await;
    assert_eq!(again.unwrap_err().code, "git_remote_exists");
    assert_eq!(hub.asked("POST /orgs/club/repos").len(), 2);
}

#[tokio::test]
async fn a_failed_push_does_not_hide_the_new_repository() {
    let repo = TestRepo::new();
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "POST /user/repos" => answer(
            201,
            json!({ "html_url": "https://github.com/ann/demo", "clone_url": "/nowhere/demo.git" }),
        ),
        _ => not_found(),
    })
    .await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let done = workspace.publish(&id, &new_remote("Ann", "demo")).await;
    let done = done.unwrap();
    assert!(!done.pushed);
    assert_eq!(done.error, Some("git_remote_missing"));
}

#[tokio::test]
async fn a_new_repository_can_stay_empty() {
    let repo = TestRepo::new();
    let bare = repo.path.with_file_name("hosted.git");
    repo.git(&["init", "-q", "--bare", bare.to_str().unwrap()]);
    let address = bare.to_str().unwrap().to_owned();
    let hub = FakeHub::start(move |line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "POST /user/repos" => answer(
            201,
            json!({ "html_url": "https://github.com/ann/demo", "clone_url": address }),
        ),
        _ => not_found(),
    })
    .await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let mut new = new_remote("ann", "demo");
    new.push = false;
    let done = workspace.publish(&id, &new).await.unwrap();
    assert!(!done.pushed && done.error.is_none(), "{done:?}");
    let on_github = || repo.git(&["ls-remote", "--heads", "origin"]);
    assert_eq!(on_github(), "", "connected, but nothing was sent");
    // Pushing later needs nothing else.
    workspace.push(&id, PushMode::Normal).await.unwrap();
    assert!(on_github().contains(&repo.head()));
}

fn run(status: &str, conclusion: Value) -> Value {
    json!({
        "id": 51_493_793_629_u64, "name": "CI", "display_title": "fix", "head_branch": "main",
        "event": "push", "status": status, "conclusion": conclusion, "run_number": 7,
        "run_attempt": 1, "head_sha": "abc", "triggering_actor": { "login": "ann" },
        "run_started_at": "2026-12-24T07:00:00Z", "updated_at": "2026-12-24T07:01:00Z",
        "html_url": "https://github.com/ann/demo/actions/runs/51493793629",
    })
}

#[tokio::test]
async fn reads_runs_and_never_sends_the_token_to_the_place_of_the_log() {
    let storage = FakeHub::start(|_, _, _| Answer {
        status: 200,
        headers: Vec::new(),
        body: "2026-12-24T07:00:00.0000000Z ##[group]Test\n##[error]It broke\n".to_owned(),
    })
    .await;
    let place = storage.url.clone();
    let hub = FakeHub::start(move |line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "GET /repos/ann/demo/actions/runs?per_page=20&page=1&branch=a%26b" => answer(
            200,
            json!({ "total_count": 21, "workflow_runs": [
                run("completed", json!("failure")), run("in_progress", Value::Null),
                run("queued", Value::Null), run("completed", json!("success")),
            ] }),
        ),
        "GET /repos/ann/demo/actions/jobs/5/logs" => Answer {
            status: 302,
            headers: vec![("location", format!("{place}/log.txt?signature=1"))],
            body: String::new(),
        },
        "POST /repos/ann/demo/actions/runs/7/cancel" => {
            answer(409, json!({ "message": "Cannot cancel a workflow run that is completed." }))
        }
        "GET /repos/ann/demo/actions/workflows?per_page=100" => answer(
            200,
            json!({ "workflows": [
                { "id": 1, "name": "CI", "path": ".github/workflows/ci.yml", "state": "active" },
                { "id": 2, "name": "By hand", "path": ".github/workflows/hand.yml", "state": "active" },
            ] }),
        ),
        _ => not_found(),
    })
    .await;
    let repo = on_github();
    repo.write(".github/workflows/ci.yml", "on: push\n");
    repo.write(".github/workflows/hand.yml", "on:\n  workflow_dispatch:\n");
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let (github, place) = workspace.on_github(&id).await.unwrap();

    let page = github.runs(&place, Some("a&b"), None).await.unwrap();
    let states: Vec<_> = page.runs.iter().map(|run| run.state).collect();
    use RunState::{Failed, Passed, Running, Waiting};
    assert_eq!(states, [Failed, Running, Waiting, Passed]);
    assert_eq!(page.runs[0].id, 51_493_793_629);
    assert_eq!(page.next_cursor.as_deref(), Some("2"));

    let log = github.job_log(&place, 5).await.unwrap();
    let lines: Vec<_> = log
        .lines
        .iter()
        .map(|line| (line.kind, line.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [(LogKind::Group, "Test"), (LogKind::Error, "It broke")]
    );
    let request = storage.asked("GET /log.txt")[0].to_lowercase();
    assert!(
        !request.contains("authorization") && !request.contains("good"),
        "{request}"
    );
    assert!(hub.asked("GET /repos/ann/demo/actions/jobs")[0].contains("Bearer good"));

    let error = github.cancel_run(&place, 7).await.unwrap_err();
    assert_eq!(error.code, "github_outdated");
    let by_hand: Vec<_> = workspace.workflows(&id).await.unwrap();
    let by_hand: Vec<_> = by_hand.iter().map(|one| one.by_hand).collect();
    assert_eq!(by_hand, [false, true]);
}

#[tokio::test]
async fn a_release_needs_its_tag_and_files_go_only_to_github() {
    let hub = FakeHub::start(|line, _, own| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "GET /repos/ann/demo/git/ref/tags/v1" => answer(200, json!({ "ref": "refs/tags/v1" })),
        "POST /repos/ann/demo/releases" => answer(
            201,
            json!({ "id": 1, "tag_name": "v1", "name": "", "draft": true, "assets": [] }),
        ),
        "GET /repos/ann/demo/releases/1" => answer(
            200,
            json!({ "draft": false, "upload_url": format!("{own}/up/1/assets{{?name,label}}") }),
        ),
        "GET /repos/ann/demo/releases/2" => answer(
            200,
            json!({ "upload_url": "http://127.0.0.1.example.com/assets{?name}" }),
        ),
        "POST /up/1/assets?name=a+b.txt" => answer(201, json!({ "name": "a.b.txt", "size": 5 })),
        _ => not_found(),
    })
    .await;
    let repo = on_github();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let (github, place) = workspace.on_github(&id).await.unwrap();
    let words = ReleaseText {
        title: String::new(),
        notes: "News".to_owned(),
        draft: true,
        prerelease: false,
    };
    let error = github.create_release(&place, "v2", &words).await;
    assert_eq!(error.unwrap_err().code, "release_tag_missing");
    assert!(hub.asked("POST /repos/ann/demo/releases").is_empty());
    let release = github.create_release(&place, "v1", &words).await.unwrap();
    assert_eq!((release.title.as_str(), release.draft), ("v1", true));

    let asset = github
        .upload(&place, 1, "a b.txt", 5, Body::from("bytes"))
        .await;
    assert_eq!(asset.unwrap().size, 5);
    assert!(hub.asked("POST /up/1/assets")[0].ends_with("bytes"));
    let error = github.upload(&place, 2, "a", 1, Body::from("x")).await;
    assert_eq!(error.unwrap_err().code, "github_failed");
    let error = github.delete_draft(&place, 1).await.unwrap_err();
    assert_eq!(error.code, "github_outdated", "it is published");
}

fn pull() -> Value {
    json!({
        "number": 3, "title": "Feature", "state": "OPEN", "isDraft": false, "author": null,
        "createdAt": "2026-12-24T07:00:00Z", "headRefName": "feature/a", "baseRefName": "main",
        "headRefOid": "abc", "isCrossRepository": false, "reviewDecision": "APPROVED",
        "comments": { "totalCount": 52 }, "mergeStateStatus": "UNSTABLE", "body": "Text",
        "commits": { "nodes": [{ "commit": { "statusCheckRollup": { "state": "FAILURE",
            "contexts": { "nodes": [
                { "__typename": "CheckRun", "name": "test", "status": "COMPLETED",
                  "conclusion": "FAILURE",
                  "checkSuite": { "workflowRun": { "databaseId": 9, "workflow": { "name": "CI" } } } },
                { "__typename": "StatusContext", "context": "preview", "state": "PENDING" },
            ] } } } }] },
        "talk": { "nodes": [{ "author": { "login": "bob" }, "body": "Second",
                              "createdAt": "2026-12-24T09:00:00Z" }] },
        "reviews": { "nodes": [
            { "author": { "login": "eva" }, "body": "", "state": "APPROVED",
              "submittedAt": "2026-12-24T08:00:00Z" },
            { "author": { "login": "eva" }, "body": "", "state": "COMMENTED",
              "submittedAt": "2026-12-24T08:30:00Z" },
        ] },
    })
}

#[tokio::test]
async fn talks_about_issues_and_merges_what_was_seen() {
    let hub = FakeHub::start(|line, body, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "POST /graphql" if body.contains("query Issues") => {
            let issue = json!({ "number": 1, "title": "Bug", "state": "CLOSED",
                "stateReason": "NOT_PLANNED", "comments": { "totalCount": 0 },
                "labels": { "nodes": [{ "name": "bug" }] } });
            let page = json!({ "hasNextPage": true, "endCursor": "next" });
            answer(
                200,
                json!({ "data": { "repository": { "issues": {
                "totalCount": 30, "pageInfo": page, "nodes": [issue] } } } }),
            )
        }
        "POST /graphql" if body.contains("query Issue(") => answer(
            200,
            json!({
                "data": { "repository": null },
                "errors": [{ "type": "NOT_FOUND", "message": "Could not resolve" }],
            }),
        ),
        "POST /graphql" => answer(
            200,
            json!({ "data": { "repository": { "pullRequest": pull() } } }),
        ),
        "PUT /repos/ann/demo/pulls/3/merge" if body.contains("\"old\"") => {
            answer(409, json!({ "message": "Head branch was modified." }))
        }
        "PUT /repos/ann/demo/pulls/3/merge" => answer(200, json!({ "merged": true })),
        "DELETE /repos/ann/demo/git/refs/heads/feature/a" => answer(204, Value::Null),
        "POST /repos/ann/demo/issues" => Answer {
            headers: vec![("retry-after", "60".to_owned())],
            ..answer(403, json!({ "message": "Slow down" }))
        },
        "PATCH /repos/ann/demo/issues/1" => answer(200, json!({})),
        "POST /repos/ann/demo/pulls" => answer(201, json!({ "number": 4 })),
        _ => not_found(),
    })
    .await;
    let repo = on_github();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let (github, place) = workspace.on_github(&id).await.unwrap();

    let page = github
        .issues(&place, ListState::Closed, None)
        .await
        .unwrap();
    assert_eq!(page.issues[0].state, IssueState::NotPlanned);
    assert_eq!(
        (page.total, page.next_cursor.as_deref()),
        (30, Some("next"))
    );
    let error = github.issue(&place, 99).await.unwrap_err();
    assert_eq!(error.code, "github_not_found");
    let new = serde_json::from_value(json!({ "title": "x" })).unwrap();
    let error = github.create_issue(&place, &new).await.unwrap_err();
    assert_eq!(error.code, "github_rate_limited");
    github.change_issue(&place, 1, Verb::Dismiss).await.unwrap();
    assert!(hub.asked("PATCH")[0].contains("not_planned"));

    let found = github.pull(&place, 3).await.unwrap();
    assert_eq!(
        (found.entry.state, found.merge),
        (PullState::Open, MergeState::Unstable)
    );
    assert_eq!(found.entry.author, "ghost");
    assert_eq!(found.earlier, 2);
    let checks: Vec<_> = found
        .check_list
        .iter()
        .map(|one| (one.name.as_str(), one.state, one.run))
        .collect();
    assert_eq!(
        checks,
        [
            ("CI / test", RunState::Failed, Some(9)),
            ("preview", RunState::Running, None)
        ]
    );
    let talk: Vec<_> = found
        .talk
        .iter()
        .map(|one| (one.author.as_str(), one.review))
        .collect();
    assert_eq!(talk, [("eva", Some(Review::Approved)), ("bob", None)]);

    let merge = |commit: &str| Merge {
        method: MergeMethod::Squash,
        commit: commit.to_owned(),
        delete_branch: true,
    };
    let error = github
        .merge_pull(&place, 3, &merge("old"))
        .await
        .unwrap_err();
    assert_eq!(error.code, "github_outdated");
    assert!(github.merge_pull(&place, 3, &merge("abc")).await.unwrap());

    // Commits that only exist here would be missing in the pull request.
    let new = |head: &str| NewPull {
        head: head.to_owned(),
        base: "main".to_owned(),
        title: "T".to_owned(),
        body: String::new(),
        draft: false,
    };
    let error = workspace.create_pull(&id, &new("main")).await.unwrap_err();
    assert_eq!(error.code, "branch_not_pushed");
    assert_eq!(workspace.create_pull(&id, &new("other")).await.unwrap(), 4);
}
