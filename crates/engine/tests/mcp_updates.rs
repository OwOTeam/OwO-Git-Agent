//! Newer versions of servers from the directory.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::directory::{DEMO, Market, add_demo, demo};
use owo_git_domain::mcp_market::Refusal;
use owo_git_engine::workspace::{Agreement, News, Reach, ServerChange, ServerView, Workspace};
use serde_json::{Value, json};

/// The same entry one version later, with one more setting that is needed.
fn publish(entry: &mut Value) {
    let server = &mut entry["server"];
    server["version"] = json!("2.5.0");
    let package = &mut server["packages"][0];
    package["version"] = json!("2.5.0");
    let variables = package["environmentVariables"].as_array_mut().unwrap();
    variables.retain(|variable| variable["name"] != "ZONE");
    variables.push(json!({ "name": "TEAM", "isRequired": true }));
}

/// Allows a tool for good, as an answer in "Ask AI" would.
async fn allow(workspace: &Workspace, view: &ServerView) {
    let change = ServerChange {
        name: view.server.name.clone(),
        reach: view.server.reach.clone(),
        on: true,
        allowed: vec!["weather.now".to_owned()],
        secret: None,
        fields: Default::default(),
        projects: Some(vec!["private".to_owned()]),
    };
    let id = &view.server.id;
    workspace.change_tool_server(id, change).await.unwrap();
}

#[tokio::test]
async fn a_newer_version_is_shown_first_and_asks_again() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let added = add_demo(&workspace).await;
    let id = added.server.id.clone();
    workspace.test_tool_server(&id).await.unwrap();
    allow(&workspace, &added).await;

    // Nothing is looked for by itself.
    let before = market.directory.asked().len();
    let view = workspace.check_mcp_market().await.unwrap().remove(0);
    assert_eq!(view.origin.unwrap().news, None);
    let asked = market.directory.asked();
    let line = "GET /v0.1/servers/io.github.example%2Fdemo-sql/versions/latest HTTP/1.1";
    assert_eq!(asked[before..], [line]);
    let error = workspace.mcp_market_update(&id).await.unwrap_err();
    assert_eq!(error.code, "no_update");

    market.directory.change(publish);
    let view = workspace.check_mcp_market().await.unwrap().remove(0);
    let news = Some(News::Newer("2.5.0".to_owned()));
    assert_eq!(view.origin.unwrap().news, news);
    let update = workspace.mcp_market_update(&id).await.unwrap();
    assert_eq!(update.now, "npx -y @example/demo-sql@2.4.1 --read-only");
    let then = "npx -y @example/demo-sql@2.5.0 --read-only";
    assert_eq!(update.then.as_deref(), Some(then));
    // The old key is still there, so only the new setting is asked about.
    let names: Vec<&str> = update.settings.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["TEAM"]);
    assert!(!serde_json::to_string(&update).unwrap().contains("hush"));

    let wish = |hash: &str, answers: &[(&str, &str)]| Agreement {
        hash: hash.to_owned(),
        answers: answers
            .iter()
            .map(|(id, answer)| ((*id).to_owned(), (*answer).to_owned()))
            .collect(),
    };
    let error = workspace
        .update_from_mcp_market(&id, wish("old", &[]))
        .await;
    assert_eq!(error.unwrap_err().code, "mcp_market_changed");
    let error = workspace
        .update_from_mcp_market(&id, wish(&update.hash, &[]))
        .await;
    assert_eq!(error.unwrap_err().code, "mcp_setting_missing");
    let same = workspace.tool_servers().await.remove(0);
    assert_eq!(same.server.allowed, ["weather.now"]);
    let calls = market.calls().len();

    let wish = wish(&update.hash, &[("variable.TEAM", "blue")]);
    let now = workspace.update_from_mcp_market(&id, wish).await.unwrap();
    assert_eq!(
        now.server.reach,
        Reach::Program {
            line: then.to_owned()
        }
    );
    // The same name can now stand for something else.
    assert!(now.server.allowed.is_empty() && now.server.on);
    let origin = now.origin.unwrap();
    assert_eq!((origin.version.as_str(), origin.news), ("2.5.0", None));
    assert_eq!(origin.projects, ["private"]);
    assert_eq!(market.calls().len(), calls, "updating started something");
    workspace.test_tool_server(&id).await.unwrap();
    let call = market.calls().pop().unwrap();
    assert_eq!(call["words"][2], "@example/demo-sql@2.5.0");
    let names = call["names"].to_string();
    assert!(names.contains("SECRET_WORD") && names.contains("TEAM") && !names.contains("ZONE"));
}

#[tokio::test]
async fn says_when_the_directory_took_a_server_back() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    market.directory.change(|entry| {
        entry["_meta"]["io.modelcontextprotocol.registry/official"]["status"] = json!("deleted");
    });
    let news = |views: Vec<ServerView>| views[0].origin.clone().unwrap().news;
    let found = workspace.check_mcp_market().await.unwrap();
    assert_eq!(news(found), Some(News::Withdrawn));
    market.directory.entries.lock().unwrap().clear();
    let found = workspace.check_mcp_market().await.unwrap();
    assert_eq!(news(found), Some(News::Gone));
    let error = workspace.mcp_market_update(&id).await.unwrap_err();
    assert_eq!(error.code, "unknown_market_server");
    // It stays on the list. Only the user takes it off.
    assert_eq!(workspace.tool_servers().await.len(), 1);
    workspace.remove_tool_server(&id).await.unwrap();
    assert!(workspace.check_mcp_market().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_newer_version_that_cannot_be_used_says_why() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    market.directory.change(|entry| {
        entry["server"]["version"] = json!("3.0.0");
        entry["server"]["packages"][0]["version"] = json!("latest");
    });
    let update = workspace.mcp_market_update(&id).await.unwrap();
    assert_eq!(
        (update.then, update.refusal),
        (None, Some(Refusal::NoVersion))
    );
    let wish = Agreement {
        hash: update.hash,
        answers: Default::default(),
    };
    let error = workspace.update_from_mcp_market(&id, wish).await;
    assert_eq!(error.unwrap_err().code, "mcp_not_addable");
}

#[tokio::test]
async fn a_server_that_was_changed_by_hand_is_no_longer_from_the_market() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let added = add_demo(&workspace).await;
    let line = "npx -y @example/demo-sql@2.4.1".to_owned();
    let change = ServerChange {
        name: "Mine".to_owned(),
        reach: Reach::Program { line },
        on: true,
        allowed: Vec::new(),
        secret: None,
        fields: Default::default(),
        projects: None,
    };
    let id = &added.server.id;
    let now = workspace.change_tool_server(id, change).await.unwrap();
    assert!(now.origin.is_none() && now.has_secret && now.server.on);
    let asked = market.directory.asked().len();
    workspace.check_mcp_market().await.unwrap();
    assert_eq!(
        market.directory.asked().len(),
        asked,
        "{DEMO} was asked about"
    );
}
