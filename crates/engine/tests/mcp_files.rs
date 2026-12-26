//! What version 1.0.0 stored about MCP servers goes on working, and it can
//! still read its file after a newer version has written it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;

use common::directory::{Market, add_demo, demo};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Reach, ServerChange, ServerView, Workspace};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The types of version 1.0.0, which refuses what it does not know. They must
/// never follow the current ones.
mod version_1_0_0 {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct File<T> {
        pub schema_version: u32,
        pub content: T,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
    pub enum Reach {
        Program { line: String },
        Address { url: String },
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ToolServer {
        pub id: String,
        pub name: String,
        pub reach: Reach,
        pub on: bool,
        pub allowed: Vec<String>,
    }

    /// The second file of the settings, which it reads when it starts.
    #[derive(Debug, Default, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct MoreSettings {
        pub agent_models: serde_json::Value,
    }
}

use version_1_0_0 as old;

fn read<T: DeserializeOwned>(file: &Path) -> T {
    let text = std::fs::read_to_string(file).unwrap();
    let read: old::File<T> = serde_json::from_str(&text).unwrap_or_else(|error| {
        panic!(
            "version 1.0.0 cannot read {}: {error}\n{text}",
            file.display()
        )
    });
    assert_eq!(read.schema_version, 1);
    read.content
}

fn write<T: Serialize>(file: &Path, content: T) {
    let file_content = old::File {
        schema_version: 1,
        content,
    };
    std::fs::write(file, serde_json::to_vec_pretty(&file_content).unwrap()).unwrap();
}

fn list(home: &Path) -> Vec<old::ToolServer> {
    read(&home.join("mcp.json"))
}

fn open(home: &Path) -> Arc<Workspace> {
    Arc::new(Workspace::open(Home::isolated_in(home)).unwrap())
}

/// Exactly what version 1.0.0 wrote: one of each kind, one switched off, and
/// tools that are allowed for good.
const STORED: &str = r#"{
  "schema_version": 1,
  "content": [
    {
      "id": "a1",
      "name": "Weather",
      "reach": { "kind": "program", "line": "python3 '/opt/my servers/weather.py' new" },
      "on": true,
      "allowed": ["weather.now"]
    },
    {
      "id": "b2",
      "name": "Wiki",
      "reach": { "kind": "address", "url": "https://wiki.example.com/mcp" },
      "on": false,
      "allowed": []
    }
  ]
}"#;

/// Keys as version 1.0.0 stored them without a keyring of the system.
const KEYS: &str = r#"{
  "schema_version": 1,
  "content": { "keys": { "mcp:a1": "SECRET_WORD=please", "mcp:b2": "token-7" } }
}"#;

fn same(views: &[ServerView]) {
    let shown: Vec<_> = views
        .iter()
        .map(|view| (view.server.name.as_str(), view.server.on, view.has_secret))
        .collect();
    assert_eq!(shown, [("Weather", true, true), ("Wiki", false, true)]);
    assert_eq!(views[0].server.allowed, ["weather.now"]);
    assert!(views.iter().all(|view| view.origin.is_none()));
}

#[tokio::test]
async fn servers_switches_keys_and_permissions_of_version_1_0_0_go_on_as_they_were() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("mcp.json"), STORED).unwrap();
    std::fs::write(home.path().join("keys.json"), KEYS).unwrap();
    let workspace = open(home.path());
    let views = workspace.tool_servers().await;
    same(&views);
    // Looking does not write anything.
    let text = std::fs::read_to_string(home.path().join("mcp.json")).unwrap();
    assert_eq!(text, STORED);
    assert!(!home.path().join("mcp.more.json").exists());

    // Switching one off and on again changes nothing else.
    for on in [true, false] {
        let wiki = &views[1].server;
        let change = ServerChange {
            name: wiki.name.clone(),
            reach: wiki.reach.clone(),
            on,
            allowed: Vec::new(),
            secret: None,
            fields: Default::default(),
            projects: None,
        };
        workspace.change_tool_server("b2", change).await.unwrap();
    }
    same(&open(home.path()).tool_servers().await);
    let line = "python3 '/opt/my servers/weather.py' new".to_owned();
    assert_eq!(list(home.path())[0].reach, old::Reach::Program { line });
}

#[tokio::test]
async fn somebody_can_go_back_to_version_1_0_0_and_forth_again() {
    let market = Market::new(vec![demo()]).await;
    let home = market.home.path();
    std::fs::write(home.join("mcp.json"), STORED).unwrap();
    std::fs::write(home.join("keys.json"), KEYS).unwrap();
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    workspace.save_settings(workspace.settings()).unwrap();
    drop(workspace);

    // Version 1.0.0 starts, and shows the new one switched off.
    let mut servers = list(home);
    assert_eq!(servers.len(), 3);
    assert!(!servers[2].on && servers[2].allowed.is_empty());
    let more = home.join("settings.more.json");
    if more.exists() {
        read::<old::MoreSettings>(&more);
    }

    // There, the user switches it on, and allows a tool.
    servers[2].on = true;
    servers[2].allowed.push("weather.now".to_owned());
    write(&home.join("mcp.json"), &servers);
    let workspace = market.open();
    let view = workspace.tool_servers().await.pop().unwrap();
    assert!(view.server.on && view.origin.is_some() && view.has_secret);
    assert_eq!(view.server.allowed, ["weather.now"]);

    // There, the user writes another command: from now on it is their own.
    let line = "npx -y something-else".to_owned();
    servers[2].reach = old::Reach::Program { line: line.clone() };
    write(&home.join("mcp.json"), &servers);
    let view = market.open().tool_servers().await.pop().unwrap();
    assert_eq!(view.server.reach, Reach::Program { line });
    assert!(view.origin.is_none());

    // There, the user removes it. Nothing about it is left for another one.
    servers.pop();
    write(&home.join("mcp.json"), &servers);
    let workspace = market.open();
    assert_eq!(workspace.tool_servers().await.len(), 2);
    workspace.agree_to_mcp_market(false).await.unwrap();
    let more = std::fs::read_to_string(home.join("mcp.more.json")).unwrap();
    assert!(!more.contains(&id), "{more}");
}
