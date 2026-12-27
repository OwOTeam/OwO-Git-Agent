//! Feedback published to the local GitHub stand-in only.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::hub::{Answer, FakeHub, answer, not_found};
use owo_git_domain::feedback::Draft;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Workspace, preview_feedback};
use serde_json::{Value, json};
use tempfile::TempDir;

const ISSUE: &str = "POST /repos/OwOTeam/OwO-Git-Agent/issues";

async fn signed_in(hub: &FakeHub) -> (TempDir, Workspace) {
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_github(&hub.url, None);
    workspace.save_github_token("test-token").await.unwrap();
    (folder, workspace)
}

fn draft() -> Draft {
    serde_json::from_value(json!({
        "kind": "bug", "title": "The window closed",
        "fields": { "happened": "Blank screen", "reproduce": "Open **Settings**" },
        "impact": "minor"
    }))
    .unwrap()
}

fn account() -> Answer {
    answer(200, json!({ "login": "ann" }))
}

#[tokio::test]
async fn creates_the_preview_in_the_program_repository() {
    let outside = FakeHub::start(|_, _, _| not_found()).await;
    let foreign_url = format!("{}/different-issue", outside.url);
    let hub = FakeHub::start(move |line, _, _| match line {
        "GET /user" => account(),
        ISSUE => answer(201, json!({ "number": 17, "html_url": foreign_url })),
        _ => not_found(),
    })
    .await;
    let (_folder, workspace) = signed_in(&hub).await;
    let draft = draft();
    let preview = preview_feedback(&draft).unwrap();
    let url = workspace.publish_feedback(&draft, "ann").await.unwrap();
    assert_eq!(url, "https://github.com/OwOTeam/OwO-Git-Agent/issues/17");
    let requests = hub.asked(ISSUE);
    assert_eq!(requests.len(), 1);
    let (headers, details) = requests[0].split_once("\r\n\r\n").unwrap();
    assert!(
        headers
            .lines()
            .any(|line| line == "authorization: Bearer test-token")
    );
    let sent: Value = serde_json::from_str(details).unwrap();
    assert_eq!(
        sent,
        json!({ "title": preview.title, "body": preview.body, "labels": ["bug"] })
    );
    assert_eq!(preview.title, "[Bug] The window closed");
    assert_eq!(
        preview.body,
        concat!(
            "### What happened\n\nBlank screen\n\n",
            "### Steps to reproduce\n\nOpen **Settings**\n\n",
            "### Impact\n\nMinor issue",
        )
    );
    assert!(outside.asked("").is_empty());
}

#[tokio::test]
async fn maps_github_errors_without_quoting_the_submitted_text() {
    for (status, header, message, expected_code, expected_detail) in [
        (401, None, "Refused", "github_token_rejected", ""),
        (403, None, "Refused", "github_refused", ""),
        (
            403,
            Some(("retry-after", "60")),
            "Wait",
            "github_rate_limited",
            "",
        ),
        (404, None, "Missing", "github_not_found", ""),
        (410, None, "Gone", "github_refused", "issues_disabled"),
        (422, None, "Echoed issue text", "github_invalid", ""),
        (
            422,
            None,
            "The endpoint has been spammed",
            "github_rate_limited",
            "",
        ),
        (429, None, "Slow down", "github_rate_limited", ""),
        (503, None, "Not available", "github_failed", "unconfirmed"),
        (0, None, "", "github_failed", "unconfirmed"),
    ] {
        let hub = FakeHub::start(move |line, _, _| match line {
            "GET /user" => account(),
            ISSUE => Answer {
                headers: header
                    .map(|(key, value)| (key, value.to_owned()))
                    .into_iter()
                    .collect(),
                ..answer(status, json!({ "message": message }))
            },
            _ => not_found(),
        })
        .await;
        let (_folder, workspace) = signed_in(&hub).await;
        let error = workspace
            .publish_feedback(&draft(), "ann")
            .await
            .unwrap_err();
        assert_eq!(
            (error.code, error.detail.as_str()),
            (expected_code, expected_detail),
            "{status}"
        );
        assert_eq!(hub.asked(ISSUE).len(), 1, "{status}");
    }
}

#[tokio::test]
async fn a_timeout_does_not_send_the_issue_again() {
    let hub = FakeHub::start_delaying(ISSUE, Duration::from_secs(30), |line, _, _| match line {
        "GET /user" => account(),
        ISSUE => answer(201, json!({ "number": 17 })),
        _ => not_found(),
    })
    .await;
    let (_folder, workspace) = signed_in(&hub).await;
    let error = workspace
        .publish_feedback(&draft(), "ann")
        .await
        .unwrap_err();
    assert_eq!(
        (error.code, error.detail.as_str()),
        ("github_failed", "unconfirmed")
    );
    assert_eq!(hub.asked(ISSUE).len(), 1);
}

#[tokio::test]
async fn never_follows_a_redirect_with_the_token_or_feedback() {
    let outside = FakeHub::start(|_, _, _| not_found()).await;
    let address = format!("{}/redirected", outside.url);
    let hub = FakeHub::start(move |line, _, _| match line {
        "GET /user" => account(),
        ISSUE => Answer {
            status: 307,
            headers: vec![("location", address.clone())],
            body: Vec::new(),
        },
        _ => not_found(),
    })
    .await;
    let (_folder, workspace) = signed_in(&hub).await;
    assert!(workspace.publish_feedback(&draft(), "ann").await.is_err());
    assert_eq!(hub.asked(ISSUE).len(), 1);
    assert!(outside.asked("").is_empty());
}

#[tokio::test]
async fn checks_the_previewed_login_and_rejects_secrets_before_sending() {
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => account(),
        _ => not_found(),
    })
    .await;
    let (_folder, workspace) = signed_in(&hub).await;
    let changed = workspace
        .publish_feedback(&draft(), "bob")
        .await
        .unwrap_err();
    assert_eq!(changed.code, "github_token_rejected");

    let unsafe_draft = serde_json::from_value(json!({
        "kind": "other", "title": "Report",
        "fields": { "content": concat!("password=", "holder-4sP3qX") }
    }))
    .unwrap();
    let unsafe_words = workspace
        .publish_feedback(&unsafe_draft, "ann")
        .await
        .unwrap_err();
    assert_eq!(
        (unsafe_words.code, unsafe_words.detail.as_str()),
        ("bad_request", "secret:content")
    );
    assert!(hub.asked(ISSUE).is_empty());
}
