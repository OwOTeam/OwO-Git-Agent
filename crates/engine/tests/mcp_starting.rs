//! What the user agrees to, and the first start of a server from the directory:
//! it can take minutes, and nothing may be left when it ends early.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;

use common::directory::{DEMO, Market, add_demo, addition, all_ended, answers, demo};
use owo_git_engine::error::EngineError;
use owo_git_engine::mcp::RemoteTool;
use owo_git_engine::workspace::{Reach, WayKind, Workspace};
use serde_json::json;
use tokio::task::JoinHandle;

type Run = JoinHandle<Result<Vec<RemoteTool>, EngineError>>;

/// Runs it for the first time, until it downloads for ever.
async fn begin(market: &Market, workspace: &Arc<Workspace>, id: &str) -> (Run, Vec<String>) {
    market.hold();
    let (theirs, server) = (Arc::clone(workspace), id.to_owned());
    let run = tokio::spawn(async move { theirs.test_tool_server(&server).await });
    let numbers = market.held().await;
    (run, numbers)
}

#[tokio::test]
async fn the_first_start_can_be_stopped() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    assert!(!workspace.tool_servers().await[0].starting);
    let (run, numbers) = begin(&market, &workspace, &id).await;
    assert!(workspace.tool_servers().await[0].starting);

    workspace.stop_tool_server(&id).unwrap();
    assert_eq!(run.await.unwrap().unwrap_err().code, "mcp_stopped");
    // Not only the first program, but also what it has started.
    assert!(all_ended(&numbers).await, "it still downloads");
    let view = workspace.tool_servers().await.remove(0);
    assert!(!view.starting && !view.server.on);
    assert!(!view.origin.unwrap().ran);

    // It can be tried again.
    std::fs::remove_file(market.runners.path().join("hold")).unwrap();
    assert!(!workspace.test_tool_server(&id).await.unwrap().is_empty());
    assert!(workspace.tool_servers().await[0].server.on);
}

#[tokio::test]
async fn removing_a_server_ends_its_first_start() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    let (run, numbers) = begin(&market, &workspace, &id).await;
    workspace.remove_tool_server(&id).await.unwrap();
    assert_eq!(run.await.unwrap().unwrap_err().code, "mcp_stopped");
    assert!(all_ended(&numbers).await, "it still downloads");
    assert!(workspace.tool_servers().await.is_empty());
    let error = workspace.stop_tool_server(&id).unwrap_err();
    assert_eq!(error.code, "unknown_mcp_server");
}

/// The key is what matters most. It goes, whatever happens to the rest.
#[tokio::test]
async fn the_key_is_deleted_even_if_a_file_cannot_be_written() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    let keys = || std::fs::read_to_string(market.home.path().join("keys.json")).unwrap();
    assert!(keys().contains("hush"));
    // A folder cannot be replaced by a file.
    let more = market.home.path().join("mcp.more.json");
    std::fs::remove_file(&more).unwrap();
    std::fs::create_dir_all(more.join("in the way")).unwrap();
    workspace.remove_tool_server(&id).await.unwrap();
    assert!(!keys().contains("hush"));
    assert!(workspace.tool_servers().await.is_empty());
}

/// A program with something that is sent without anybody typing it.
#[tokio::test]
async fn what_is_shown_is_what_is_kept_and_run() {
    let mut entry = demo();
    let package = &mut entry["server"]["packages"][0];
    package["packageArguments"] = json!([{ "type": "named", "name": "--level", "value": "{level}",
        "variables": { "level": { "default": "2" } } }]);
    let variables = package["environmentVariables"].as_array_mut().unwrap();
    variables.push(json!({ "name": "MODE", "value": "on" }));
    let market = Market::new(vec![entry]).await;
    let workspace = market.agreed().await;
    let detail = workspace.mcp_market_detail(DEMO).await.unwrap();
    let asked = market.directory.asked().len();
    let show = |list: &[(&str, &str)]| {
        let shown = workspace.show_from_mcp_market(&detail.hash, WayKind::Program, &answers(list));
        shown.unwrap()
    };
    let first = show(&[]);
    let whole = "npx -y @example/demo-sql@2.4.1 --level 2";
    assert_eq!(first.shown.place, whole);
    let with = ["SECRET_WORD={SECRET_WORD}", "ZONE=eu", "MODE=on"];
    assert_eq!(first.shown.with, with);
    let key = ("variable.SECRET_WORD", "hush");
    let shown = show(&[key]);
    assert_eq!(shown.shown.with, ["SECRET_WORD=•••", "ZONE=eu", "MODE=on"]);
    // Nobody hears that somebody is typing.
    assert_eq!(market.directory.asked().len(), asked);

    // Whoever has seen something else has not agreed to this.
    let mut other = addition(&workspace, &detail, WayKind::Program, &[key]);
    other.seen = show(&[key, ("argument.level", "")]).seen;
    let error = workspace.add_from_mcp_market(other).await.unwrap_err();
    assert_eq!(error.code, "mcp_market_changed");

    let wish = addition(&workspace, &detail, WayKind::Program, &[key]);
    let added = workspace.add_from_mcp_market(wish).await.unwrap();
    let line = whole.to_owned();
    assert_eq!(added.server.reach, Reach::Program { line });
    assert_eq!(added.origin.unwrap().with, shown.shown.with);
    workspace.test_tool_server(&added.server.id).await.unwrap();
    let call = market.calls().remove(0);
    let words: Vec<&str> = whole.split(' ').collect();
    assert_eq!(call["words"], json!(words));
    let names = call["names"].to_string();
    assert!(names.contains("ZONE") && names.contains("MODE"), "{names}");
}
