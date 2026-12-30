//! Repositories, runs, releases, issues and pull requests, with a small local
//! server instead of GitHub.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::hub::{Answer, FakeHub, answer, not_found, open};
use owo_git_domain::workflow::LogKind;
use owo_git_engine::github::{
    Body, GitHub, IssueState, ListState, Merge, MergeMethod, MergeState, NewPull, PullState,
    ReleaseText, Review, RunState, Verb,
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn on_github() -> TestRepo {
    let repo = TestRepo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
    repo
}

fn default_readme(path: &str) -> Answer {
    answer(200, json!({ "path": path, "content": "IyBEZW1vCg==" }))
}

#[tokio::test]
async fn lists_readme_languages_once_and_reads_only_listed_paths() {
    const CONTENTS: &str = "GET /repos/ann/demo/contents/docs%20%23";
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /repos/ann/demo/readme" => default_readme("docs #/README.zh-CN.md"),
        CONTENTS => answer(
            200,
            json!([
                { "type": "file", "path": "docs #/README.zh-CN.md" },
                { "type": "file", "path": "docs #/README_en.markdown" },
                { "type": "file", "path": "docs #/README.dev.md" },
                { "type": "file", "path": "docs #/nested/README.de.md" },
                { "type": "dir", "path": "docs #/README-pt_BR.md" },
                { "type": "symlink", "path": "docs #/README.it.md" },
            ]),
        ),
        "GET /repos/ann/demo/contents/docs%20%23/README_en.markdown" => Answer {
            status: 200,
            headers: Vec::new(),
            body: b"# English\n".to_vec(),
        },
        _ => not_found(),
    })
    .await;
    let github = GitHub::new(&hub.url, "good".to_owned()).unwrap();
    let place = ("ann".to_owned(), "demo".to_owned());
    let readme = github.readme(&place, None).await.unwrap().unwrap();
    assert_eq!(readme.language.as_deref(), Some("zh-CN"));
    assert_eq!(readme.text, "# Demo\n");
    assert_eq!(readme.others.len(), 1);
    let other = &readme.others[0];
    assert_eq!(other.path, "docs #/README_en.markdown");
    assert_eq!(other.language, "en");
    assert_eq!(hub.asked("GET /repos/ann/demo/contents").len(), 1);

    for path in [
        "docs #/README.de.md",
        "docs #/README.dev.md",
        "../README.en.md",
    ] {
        let error = github.readme(&place, Some(path)).await.unwrap_err();
        assert_eq!(error.code, "bad_path", "{path}");
    }
    assert_eq!(hub.asked("GET /repos/ann/demo/contents").len(), 4);
    assert!(hub.asked(&format!("{CONTENTS}/")).is_empty());

    let translation = github
        .readme(&place, Some(&other.path))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(translation.path, other.path);
    assert_eq!(translation.language.as_deref(), Some("en"));
    assert_eq!(translation.text, "# English\n");
    assert_eq!(translation.others, readme.others);
    assert_eq!(hub.asked(&format!("{CONTENTS}/")).len(), 1);
}

#[tokio::test]
async fn readme_remains_when_its_folder_cannot_be_listed() {
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /repos/ann/demo/readme" => default_readme("README.md"),
        "GET /repos/ann/demo/contents" => answer(403, json!({ "message": "Forbidden" })),
        _ => not_found(),
    })
    .await;
    let github = GitHub::new(&hub.url, "good".to_owned()).unwrap();
    let place = ("ann".to_owned(), "demo".to_owned());
    let readme = github.readme(&place, None).await.unwrap().unwrap();
    assert_eq!(readme.path, "README.md");
    assert_eq!(readme.text, "# Demo\n");
    assert_eq!(readme.language, None);
    assert!(readme.others.is_empty());
    assert_eq!(hub.asked("GET /repos/ann/demo/contents").len(), 1);

    let empty = ("ann".to_owned(), "empty".to_owned());
    assert_eq!(github.readme(&empty, None).await.unwrap(), None);
    assert!(hub.asked("GET /repos/ann/empty/contents").is_empty());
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
        body: "2026-12-24T07:00:00.0000000Z ##[group]Test\n##[error]It broke\n".into(),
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
            body: Vec::new(),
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

/// Servers close connections that rest. If that happens just when the next
/// request is sent, nobody knows whether it arrived, so it is not repeated.
#[tokio::test]
async fn a_connection_that_rested_is_not_used_again() {
    const ONE_ANSWER: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
    let place = ("ann".to_owned(), "demo".to_owned());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut request = [0; 4096];
                let _ = socket.read(&mut request).await;
                let _ = socket.write_all(ONE_ANSWER.as_bytes()).await;
                // Whoever comes back over this connection finds it closed.
                let _ = socket.read(&mut request).await;
            });
        }
    });
    let github = GitHub::new(&url, "token".to_owned()).unwrap();
    assert!(github.workflows(&place).await.is_ok());
    tokio::time::sleep(std::time::Duration::from_millis(4500)).await;
    assert!(github.workflows(&place).await.is_ok());
}
