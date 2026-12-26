//! A star for this program, from its own window.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};

use common::TestRepo;
use common::hub::{Answer, FakeHub, answer, not_found, open};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{KeepsakeView, Thanks, Workspace};
use serde_json::{Value, json};

const STAR: &str = "/user/starred/OwOTeam/OwO-Git-Agent";
const REPOSITORY: &str = "/repos/OwOTeam/OwO-Git-Agent";
/// Without the one of the user.
const BEFORE: u64 = 127;

/// Remembers one star, as GitHub does.
async fn hub(may: bool) -> FakeHub {
    hub_with(may, false).await
}

async fn hub_with(may: bool, has_star: bool) -> FakeHub {
    let starred = AtomicBool::new(has_star);
    FakeHub::start(move |line, _, _| {
        let (method, address) = line.split_once(' ').unwrap_or_default();
        let empty = || Answer {
            body: Vec::new(),
            ..answer(204, Value::Null)
        };
        match (method, address) {
            ("GET", "/user") => answer(200, json!({ "login": "ann" })),
            ("GET", STAR) if starred.load(Ordering::Relaxed) => empty(),
            ("GET", REPOSITORY) => {
                let count = BEFORE + u64::from(starred.load(Ordering::Relaxed));
                answer(200, json!({ "private": false, "stargazers_count": count }))
            }
            ("PUT" | "DELETE", STAR) if may => {
                starred.store(method == "PUT", Ordering::Relaxed);
                empty()
            }
            _ => not_found(),
        }
    })
    .await
}

/// What a restart of the program finds again.
#[allow(clippy::unwrap_used)]
fn view(workspace: &Workspace) -> (bool, bool) {
    let KeepsakeView { has_star, put_away } = workspace.keepsake().unwrap();
    (has_star, put_away)
}

#[tokio::test]
async fn gives_a_star_and_takes_it_back() {
    let (hub, repo) = (hub(true).await, TestRepo::new());
    let (_folder, workspace, _) = open(&hub, &repo).await;
    assert_eq!(workspace.star().await.unwrap(), Some(false));
    for _ in 0..2 {
        workspace.give_star().await.unwrap();
        assert_eq!(workspace.star().await.unwrap(), Some(true));
    }
    workspace.take_star().await.unwrap();
    assert_eq!(workspace.star().await.unwrap(), Some(false));
    let asked = hub.asked("PUT ");
    assert_eq!(asked.len(), 2);
    assert!(asked[0].to_lowercase().contains("content-length: 0"));
}

#[tokio::test]
async fn only_the_first_star_is_celebrated_and_with_its_number() {
    let (hub, repo) = (hub(true).await, TestRepo::new());
    let (folder, workspace, _) = open(&hub, &repo).await;
    assert_eq!(view(&workspace), (false, false));
    let first = Thanks {
        first: true,
        number: Some(BEFORE + 1),
    };
    assert_eq!(workspace.give_star().await.unwrap(), first);
    assert_eq!(view(&workspace), (true, false));
    workspace.put_keepsake_away(true).unwrap();

    workspace.take_star().await.unwrap();
    assert_eq!(view(&workspace), (false, true));
    // Neither again, nor by saying so, nor after a restart.
    let again = Thanks {
        first: false,
        number: None,
    };
    let counted = hub.asked(&format!("GET {REPOSITORY}")).len();
    assert_eq!(workspace.give_star().await.unwrap(), again);
    assert_eq!(workspace.had_star(), again);
    assert_eq!(hub.asked(&format!("GET {REPOSITORY}")).len(), counted);
    drop(workspace);
    let later = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    assert_eq!(view(&later), (true, true));
    assert_eq!(later.had_star(), again);
}

#[tokio::test]
async fn a_star_from_the_page_of_github_has_no_number() {
    let (hub, repo) = (hub_with(true, true).await, TestRepo::new());
    let (_folder, workspace, _) = open(&hub, &repo).await;
    let thanks = workspace.give_star().await.unwrap();
    assert_eq!((thanks.first, thanks.number), (true, None));
}

#[tokio::test]
async fn a_star_that_is_there_already_is_shown_without_a_word() {
    let (hub, repo) = (hub_with(true, true).await, TestRepo::new());
    let (_folder, workspace, _) = open(&hub, &repo).await;
    assert_eq!(workspace.star().await.unwrap(), Some(true));
    assert_eq!(view(&workspace), (true, false));
    // Nobody has been thanked for it.
    assert!(workspace.had_star().first);
}

#[tokio::test]
async fn a_token_without_the_right_is_told_so() {
    let (hub, repo) = (hub(false).await, TestRepo::new());
    let (_folder, workspace, _) = open(&hub, &repo).await;
    let error = workspace.give_star().await.unwrap_err();
    assert_eq!(error.code, "github_refused");
    // Nothing to celebrate, and nothing on the wall.
    assert_eq!(view(&workspace), (false, false));
    assert!(workspace.had_star().first);
}

#[tokio::test]
async fn without_a_sign_in_nobody_is_asked() {
    let hub = hub(true).await;
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_github(&hub.url, None);
    assert_eq!(workspace.star().await.unwrap(), None);
    let error = workspace.give_star().await.unwrap_err();
    assert_eq!(error.code, "github_signed_out");
    // Whoever gave it on the page of GitHub says so. The number is not known.
    let thanks = workspace.had_star();
    assert_eq!((thanks.first, thanks.number), (true, None));
    assert_eq!(view(&workspace), (true, false));
    assert!(hub.asked("").is_empty());
}

#[tokio::test]
async fn a_damaged_file_only_costs_the_celebration() {
    let (hub, repo) = (hub(true).await, TestRepo::new());
    let (folder, workspace, _) = open(&hub, &repo).await;
    let file = folder.path().join("star.json");
    std::fs::write(&file, "{").unwrap();
    // The star is given all the same, and the file stays as it was found.
    assert!(!workspace.give_star().await.unwrap().first);
    assert_eq!(workspace.star().await.unwrap(), Some(true));
    assert_eq!(workspace.keepsake().unwrap_err().code, "bad_file");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{");
}
