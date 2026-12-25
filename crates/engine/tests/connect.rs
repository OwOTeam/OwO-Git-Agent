//! Giving the tools of this program to the agents of the user, with stand-ins.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use owo_git_domain::board::Agent;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use serde_json::{Value, json};

fn open(home: &Path, claude: &str) -> Workspace {
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    workspace.with_agents(&agents.join(claude), &agents.join("codex"))
}

fn claude_file(home: &Path) -> PathBuf {
    let folder = home.join("agents/claude");
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(".claude.json")
}

fn claude_entry(home: &Path) -> Value {
    let text = std::fs::read_to_string(claude_file(home)).unwrap();
    let settings: Value = serde_json::from_str(&text).unwrap();
    settings["mcpServers"]["owo-git-agent"].clone()
}

/// Codex and Claude Code: on this computer, and connected.
async fn state(workspace: &Workspace) -> [(bool, bool); 2] {
    let found = workspace.connected_tools().await;
    assert_eq!(
        (found[0].agent, found[1].agent),
        (Agent::Codex, Agent::Claude)
    );
    [0, 1].map(|at| (found[at].installed, found[at].connected))
}

#[tokio::test]
async fn connects_one_agent_and_leaves_the_other() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "claude");
    assert_eq!(state(&workspace).await, [(true, false), (true, false)]);
    let program = Path::new("/opt/owo git agent");
    workspace
        .connect_tools(Agent::Claude, program)
        .await
        .unwrap();
    assert_eq!(state(&workspace).await, [(true, false), (true, true)]);
    let entry = std::fs::read_to_string(home.path().join("tools-claude")).unwrap();
    assert!(
        entry.starts_with("mcp add-json --scope user owo-git-agent {"),
        "{entry}"
    );
    let entry = claude_entry(home.path());
    assert_eq!(entry["command"], "/opt/owo git agent");
    assert_eq!(entry["args"], json!(["mcp"]));
    // Longer than the user has, because Git needs time as well.
    assert_eq!(entry["timeout"], 1_800_000);
    // Again, for a program that was moved.
    workspace
        .connect_tools(Agent::Claude, program)
        .await
        .unwrap();
    workspace.disconnect_tools(Agent::Claude).await.unwrap();
    assert_eq!(state(&workspace).await, [(true, false), (true, false)]);
}

#[tokio::test]
async fn an_agent_that_cannot_read_its_settings_does_not_touch_them() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("unreadable-codex"), "").unwrap();
    let workspace = open(home.path(), "claude");
    let program = Path::new("/opt/owo");
    let error = workspace
        .connect_tools(Agent::Codex, program)
        .await
        .unwrap_err();
    assert_eq!(error.code, "agent_failed");
    assert!(error.detail.contains("cannot be read"), "{}", error.detail);
    assert!(!home.path().join("tools-codex").exists());
    workspace
        .connect_tools(Agent::Claude, program)
        .await
        .unwrap();
    assert_eq!(state(&workspace).await, [(true, false), (true, true)]);
}

#[tokio::test]
async fn says_which_agents_are_not_on_this_computer() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "missing");
    assert_eq!(state(&workspace).await, [(true, false), (false, false)]);
    let error = workspace
        .connect_tools(Agent::Claude, Path::new("/opt/owo"))
        .await;
    assert_eq!(error.unwrap_err().code, "agent_not_found");
}

const HASTY: &str =
    "# Mine\nmodel = \"x\"\n\n[mcp_servers.owo-git-agent]\ncommand = \"/old\"\n\n[tui]\nx = 1\n";

fn settings(home: &Path) -> std::path::PathBuf {
    let folder = home.join("agents/codex");
    std::fs::create_dir_all(&folder).unwrap();
    folder.join("config.toml")
}

async fn codex(workspace: &Workspace) -> (Option<u64>, bool) {
    let found = &workspace.connected_tools().await[0];
    (found.waits, found.is_hasty)
}

#[tokio::test]
async fn codex_waits_as_long_as_the_user_may_take() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "claude");
    let file = settings(home.path());
    // Connected by an older version of this program, which is not changed by itself.
    std::fs::write(&file, HASTY).unwrap();
    assert_eq!(codex(&workspace).await, (Some(50), true));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), HASTY);
    workspace.wait_longer(Agent::Codex).await.unwrap();
    assert_eq!(codex(&workspace).await, (Some(590), false));
    let longer = HASTY.replace("\"/old\"\n", "\"/old\"\ntool_timeout_sec = 600\n");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), longer);

    // Connecting takes care of it.
    let program = Path::new("/new");
    workspace
        .connect_tools(Agent::Codex, program)
        .await
        .unwrap();
    assert_eq!(codex(&workspace).await, (Some(590), false));
    workspace.disconnect_tools(Agent::Codex).await.unwrap();
    assert_eq!(codex(&workspace).await, (None, false));
    let left = std::fs::read_to_string(&file).unwrap();
    assert!(
        left.starts_with("# Mine\n") && left.contains("[tui]"),
        "{left}"
    );
}

#[tokio::test]
async fn settings_of_codex_that_make_trouble_stay_as_they_were() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "claude");
    let file = settings(home.path());
    let same = |text: &str| assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    for broken in ["model = \n", "[mcp_servers.other]\ncommand = \"a\"\n"] {
        std::fs::write(&file, broken).unwrap();
        let error = workspace.wait_longer(Agent::Codex).await.unwrap_err();
        assert_eq!(error.code, "skill_settings_unreadable");
        same(broken);
    }
    // Codex does not accept what was written, so it goes back.
    std::fs::write(&file, HASTY).unwrap();
    std::fs::write(home.path().join("stubborn-codex"), "").unwrap();
    let error = workspace.wait_longer(Agent::Codex).await.unwrap_err();
    assert_eq!(error.code, "agent_failed");
    same(HASTY);
    // The connection counts all the same.
    workspace
        .connect_tools(Agent::Codex, Path::new("/new"))
        .await
        .unwrap();
    assert_eq!(codex(&workspace).await, (Some(50), true));
}

#[tokio::test]
async fn claude_code_says_how_long_it_waits() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "claude");
    let claude = async || {
        let found = &workspace.connected_tools().await[1];
        (found.waits, found.is_hasty)
    };
    let own = |timeout: Option<u64>| {
        // Connected by an older version, and the user has added something.
        let mut entry =
            json!({ "type": "stdio", "command": "/old", "args": ["mcp"], "env": { "A": "b" } });
        if let Some(timeout) = timeout {
            entry["timeout"] = json!(timeout);
        }
        entry
    };
    let write = |entry: &Value| {
        let settings = json!({ "theme": "dark", "mcpServers": {
            "other": { "command": "x" }, "owo-git-agent": entry } });
        std::fs::write(claude_file(home.path()), settings.to_string()).unwrap();
    };
    for (timeout, expected) in [
        (None, (Some(600), true)),
        // Too short to count for Claude Code, so it is the same as none.
        (Some(500), (Some(600), true)),
        (Some(300_000), (Some(290), true)),
        (Some(600_000), (Some(590), false)),
        (Some(3_600_000), (Some(600), false)),
    ] {
        write(&own(timeout));
        assert_eq!(claude().await, expected, "{timeout:?}");
        // Looking changes nothing.
        assert_eq!(claude_entry(home.path()), own(timeout));
    }
    write(&own(None));
    workspace.wait_longer(Agent::Claude).await.unwrap();
    assert_eq!(claude().await, (Some(600), false));
    assert_eq!(claude_entry(home.path()), own(Some(1_800_000)));
    let text = std::fs::read_to_string(claude_file(home.path())).unwrap();
    assert!(
        text.contains("\"other\"") && text.contains("dark"),
        "{text}"
    );
}

#[tokio::test]
async fn claude_code_is_connected_even_if_it_takes_no_limit() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "claude");
    std::fs::write(home.path().join("stubborn-claude"), "").unwrap();
    let program = Path::new("/opt/owo");
    workspace
        .connect_tools(Agent::Claude, program)
        .await
        .unwrap();
    let entry = claude_entry(home.path());
    assert_eq!(
        (&entry["command"], &entry["timeout"]),
        (&json!("/opt/owo"), &Value::Null)
    );
    let error = workspace.wait_longer(Agent::Claude).await.unwrap_err();
    assert_eq!(error.code, "agent_failed");
    // Taken out and put back.
    assert_eq!(claude_entry(home.path()), entry);
    std::fs::write(claude_file(home.path()), "{").unwrap();
    let error = workspace.wait_longer(Agent::Claude).await.unwrap_err();
    assert_eq!(error.code, "skill_settings_unreadable");
    assert_eq!(
        std::fs::read_to_string(claude_file(home.path())).unwrap(),
        "{"
    );
}
