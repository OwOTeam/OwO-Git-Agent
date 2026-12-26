//! A star for this program, from its own window.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};

use common::TestRepo;
use common::hub::{Answer, FakeHub, answer, not_found, open};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use serde_json::{Value, json};

const STAR: &str = "/user/starred/OwOTeam/OwO-Git-Agent";

/// Remembers one star, as GitHub does.
async fn hub(may: bool) -> FakeHub {
    let starred = AtomicBool::new(false);
    FakeHub::start(move |line, _, _| {
        let (method, address) = line.split_once(' ').unwrap_or_default();
        let empty = || Answer {
            body: Vec::new(),
            ..answer(204, Value::Null)
        };
        match (method, address) {
            ("GET", "/user") => answer(200, json!({ "login": "ann" })),
            ("GET", STAR) if starred.load(Ordering::Relaxed) => empty(),
            ("PUT" | "DELETE", STAR) if may => {
                starred.store(method == "PUT", Ordering::Relaxed);
                empty()
            }
            _ => not_found(),
        }
    })
    .await
}

#[tokio::test]
async fn gives_a_star_and_takes_it_back() {
    let (hub, repo) = (hub(true).await, TestRepo::new());
    let (_folder, workspace, _) = open(&hub, &repo).await;
    assert_eq!(workspace.star().await.unwrap(), Some(false));
    for on in [true, true, false] {
        workspace.set_star(on).await.unwrap();
        assert_eq!(workspace.star().await.unwrap(), Some(on));
    }
    let asked = hub.asked("PUT ");
    assert_eq!(asked.len(), 2);
    assert!(asked[0].to_lowercase().contains("content-length: 0"));
}

#[tokio::test]
async fn a_token_without_the_right_is_told_so() {
    let (hub, repo) = (hub(false).await, TestRepo::new());
    let (_folder, workspace, _) = open(&hub, &repo).await;
    let error = workspace.set_star(true).await.unwrap_err();
    assert_eq!(error.code, "github_refused");
}

#[tokio::test]
async fn without_a_sign_in_nobody_is_asked() {
    let hub = hub(true).await;
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_github(&hub.url, None);
    assert_eq!(workspace.star().await.unwrap(), None);
    let error = workspace.set_star(true).await.unwrap_err();
    assert_eq!(error.code, "github_signed_out");
    assert!(hub.asked("").is_empty());
}
