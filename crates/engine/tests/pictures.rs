//! Pictures from the internet. A stand-in for the proxy of the user plays all
//! websites, and their names do not exist.
#![allow(clippy::unwrap_used)]

mod common;

use common::server::FakeServer;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg'/>";
const BADGE: &str = "http://img.example/badge.svg";

fn workspace(folder: &tempfile::TempDir, server: &FakeServer, on: bool) -> Workspace {
    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    let workspace = workspace.with_picture_proxy(&server.url);
    switch(&workspace, on);
    workspace
}

fn switch(workspace: &Workspace, on: bool) {
    let mut settings = workspace.settings();
    settings.online_pictures = on;
    workspace.save_settings(settings).unwrap();
}

/// The code of the error, or the kind of the picture.
async fn get(workspace: &Workspace, address: &str) -> &'static str {
    match workspace.online_picture(address).await {
        Ok(picture) => picture.media_type,
        Err(error) => error.code,
    }
}

#[tokio::test]
async fn nothing_is_fetched_unless_the_user_wants_it() {
    let server = FakeServer::start(200, "image/svg+xml", SVG.to_owned()).await;
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    let workspace = workspace.with_picture_proxy(&server.url);
    assert!(!workspace.settings().online_pictures);
    assert_eq!(get(&workspace, BADGE).await, "pictures_off");
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_picture_is_kept_in_memory_until_it_is_switched_off() {
    let server = FakeServer::start(200, "text/plain", SVG.to_owned()).await;
    let folder = tempfile::tempdir().unwrap();
    let workspace = workspace(&folder, &server, true);
    let count = || server.requests.lock().unwrap().len();
    // The content counts, not what the server says about it.
    assert_eq!(get(&workspace, BADGE).await, "image/svg+xml");
    assert_eq!(get(&workspace, BADGE).await, "image/svg+xml");
    assert_eq!(count(), 1);

    let request = server.requests.lock().unwrap()[0].to_lowercase();
    assert!(request.starts_with("get http://img.example/badge.svg"));
    for private in ["cookie", "referer", "authorization"] {
        assert!(!request.contains(private), "{request}");
    }

    switch(&workspace, false);
    assert_eq!(get(&workspace, BADGE).await, "pictures_off");
    switch(&workspace, true);
    assert_eq!(get(&workspace, BADGE).await, "image/svg+xml");
    assert_eq!(count(), 2);
}

#[tokio::test]
async fn the_network_of_the_user_is_out_of_reach() {
    let server = FakeServer::start(200, "image/svg+xml", SVG.to_owned()).await;
    let folder = tempfile::tempdir().unwrap();
    let workspace = workspace(&folder, &server, true);
    for address in [
        server.url.as_str(),
        "http://localhost/a.png",
        "http://2130706433/a.png",
        "http://192.168.1.1/reboot",
        "http://[::1]/a.png",
        "http://router/reboot",
        "http://nas.local/a.png",
        "file:///etc/passwd",
        "//img.example/badge.svg",
        "nonsense",
    ] {
        assert_eq!(
            get(&workspace, address).await,
            "picture_refused",
            "{address}"
        );
    }
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_website_cannot_lead_into_the_network_of_the_user() {
    // A header more, because the server only knows one.
    let elsewhere = "text/plain\r\nlocation: http://192.168.1.1/reboot";
    let server = FakeServer::start(302, elsewhere, String::new()).await;
    let folder = tempfile::tempdir().unwrap();
    let workspace = workspace(&folder, &server, true);
    assert_eq!(get(&workspace, BADGE).await, "picture_refused");
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn follows_a_website_but_not_for_ever() {
    let onwards = "text/plain\r\nlocation: /next.svg";
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![
        (302, onwards, String::new()),
        (200, "image/svg+xml", SVG.to_owned()),
    ];
    let server = FakeServer::in_turn(answers).await;
    let found = workspace(&folder, &server, true);
    assert_eq!(get(&found, BADGE).await, "image/svg+xml");
    let last = server.requests.lock().unwrap()[1].clone();
    assert!(
        last.starts_with("GET http://img.example/next.svg"),
        "{last}"
    );

    let server = FakeServer::start(302, onwards, String::new()).await;
    let lost = workspace(&folder, &server, true);
    assert_eq!(get(&lost, BADGE).await, "picture_unreachable");
    assert_eq!(server.requests.lock().unwrap().len(), 6);
}

#[tokio::test]
async fn only_pictures_of_a_reasonable_size_are_shown() {
    let folder = tempfile::tempdir().unwrap();
    let large = format!("{SVG}{}", " ".repeat(10_000_000));
    for (status, body, expected) in [
        (200, "<html>Sign in</html>".to_owned(), "picture_unusable"),
        (200, large, "picture_unusable"),
        (404, SVG.to_owned(), "picture_unreachable"),
    ] {
        let server = FakeServer::start(status, "image/svg+xml", body).await;
        let workspace = workspace(&folder, &server, true);
        assert_eq!(get(&workspace, BADGE).await, expected);
    }
}
