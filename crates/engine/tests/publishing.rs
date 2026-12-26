//! Creating repositories, with a small local server instead of GitHub.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::hub::{FakeHub, answer, not_found, open};
use owo_git_domain::transfer::Kind;
use owo_git_engine::git::PushMode;
use owo_git_engine::github::NewRepository;
use owo_git_engine::workspace::{NewRemote, TransferOutcome};
use serde_json::json;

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
        accepted: Vec::new(),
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
    let transfer = workspace.transfers().pop().unwrap();
    assert_eq!(transfer.kind, Kind::Publish);
    assert_eq!(transfer.end.unwrap().outcome, TransferOutcome::Done);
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
    let transfer = workspace.transfers().pop().unwrap();
    assert_eq!(transfer.kind, Kind::Publish);
    assert_eq!(transfer.end.unwrap().error, done.error);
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
    workspace
        .push(&id, PushMode::Normal, &[], None)
        .await
        .unwrap();
    assert!(on_github().contains(&repo.head()));
    assert!(
        workspace
            .transfers()
            .iter()
            .all(|transfer| transfer.kind != Kind::Publish)
    );
}
