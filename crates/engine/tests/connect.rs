//! Giving the tools of this program to the agents of the user, with stand-ins.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ToolAgent, Workspace};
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

/// Codex, Claude Code and Antigravity: on this computer, and connected.
async fn state(workspace: &Workspace) -> [(bool, bool); 3] {
    let found = workspace.connected_tools().await;
    assert_eq!(
        (found[0].agent, found[1].agent, found[2].agent),
        (ToolAgent::Codex, ToolAgent::Claude, ToolAgent::Antigravity)
    );
    [0, 1, 2].map(|at| (found[at].installed, found[at].connected))
}

#[tokio::test]
async fn connects_one_agent_and_leaves_the_other() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "claude");
    assert_eq!(
        state(&workspace).await,
        [(true, false), (true, false), (false, false)]
    );
    let program = Path::new("/opt/owo git agent");
    workspace
        .connect_tools(ToolAgent::Claude, program)
        .await
        .unwrap();
    assert_eq!(
        state(&workspace).await,
        [(true, false), (true, true), (false, false)]
    );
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
        .connect_tools(ToolAgent::Claude, program)
        .await
        .unwrap();
    workspace.disconnect_tools(ToolAgent::Claude).await.unwrap();
    assert_eq!(
        state(&workspace).await,
        [(true, false), (true, false), (false, false)]
    );
}

#[tokio::test]
async fn an_agent_that_cannot_read_its_settings_does_not_touch_them() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("unreadable-codex"), "").unwrap();
    let workspace = open(home.path(), "claude");
    let program = Path::new("/opt/owo");
    let error = workspace
        .connect_tools(ToolAgent::Codex, program)
        .await
        .unwrap_err();
    assert_eq!(error.code, "agent_failed");
    assert!(error.detail.contains("cannot be read"), "{}", error.detail);
    assert!(!home.path().join("tools-codex").exists());
    workspace
        .connect_tools(ToolAgent::Claude, program)
        .await
        .unwrap();
    assert_eq!(
        state(&workspace).await,
        [(true, false), (true, true), (false, false)]
    );
}

#[tokio::test]
async fn says_which_agents_are_not_on_this_computer() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "missing");
    assert_eq!(
        state(&workspace).await,
        [(true, false), (false, false), (false, false)]
    );
    let error = workspace
        .connect_tools(ToolAgent::Claude, Path::new("/opt/owo"))
        .await;
    assert_eq!(error.unwrap_err().code, "agent_not_found");
    let error = workspace
        .connect_tools(ToolAgent::Antigravity, Path::new("/opt/owo"))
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
    workspace.wait_longer(ToolAgent::Codex).await.unwrap();
    assert_eq!(codex(&workspace).await, (Some(590), false));
    let longer = HASTY.replace("\"/old\"\n", "\"/old\"\ntool_timeout_sec = 600\n");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), longer);

    // Connecting takes care of it.
    let program = Path::new("/new");
    workspace
        .connect_tools(ToolAgent::Codex, program)
        .await
        .unwrap();
    assert_eq!(codex(&workspace).await, (Some(590), false));
    workspace.disconnect_tools(ToolAgent::Codex).await.unwrap();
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
        let error = workspace.wait_longer(ToolAgent::Codex).await.unwrap_err();
        assert_eq!(error.code, "skill_settings_unreadable");
        same(broken);
    }
    // Codex does not accept what was written, so it goes back.
    std::fs::write(&file, HASTY).unwrap();
    std::fs::write(home.path().join("stubborn-codex"), "").unwrap();
    let error = workspace.wait_longer(ToolAgent::Codex).await.unwrap_err();
    assert_eq!(error.code, "agent_failed");
    same(HASTY);
    // The connection counts all the same.
    workspace
        .connect_tools(ToolAgent::Codex, Path::new("/new"))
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
    workspace.wait_longer(ToolAgent::Claude).await.unwrap();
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
        .connect_tools(ToolAgent::Claude, program)
        .await
        .unwrap();
    let entry = claude_entry(home.path());
    assert_eq!(
        (&entry["command"], &entry["timeout"]),
        (&json!("/opt/owo"), &Value::Null)
    );
    let error = workspace.wait_longer(ToolAgent::Claude).await.unwrap_err();
    assert_eq!(error.code, "agent_failed");
    // Taken out and put back.
    assert_eq!(claude_entry(home.path()), entry);
    std::fs::write(claude_file(home.path()), "{").unwrap();
    let error = workspace.wait_longer(ToolAgent::Claude).await.unwrap_err();
    assert_eq!(error.code, "skill_settings_unreadable");
    assert_eq!(
        std::fs::read_to_string(claude_file(home.path())).unwrap(),
        "{"
    );
}

fn antigravity_file(home: &Path) -> PathBuf {
    let folder = home.join("user").join(".gemini").join("config");
    std::fs::create_dir_all(&folder).unwrap();
    folder.join("mcp_config.json")
}

async fn antigravity(workspace: &Workspace) -> (bool, bool, Option<u64>, bool) {
    let found = &workspace.connected_tools().await[2];
    (
        found.installed,
        found.connected,
        found.waits,
        found.is_hasty,
    )
}

#[tokio::test]
async fn antigravity_edits_only_its_entry_and_restores_every_byte() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "missing");
    let file = antigravity_file(home.path());
    let before = "{\r\n  \"mcpServers\": {\r\n    \"other\": { \"command\": \"node\", \"args\": [\"a.js\"] }\r\n  },\r\n  \"keep\": 1.50\r\n}";
    std::fs::write(&file, before).unwrap();
    assert_eq!(antigravity(&workspace).await, (true, false, None, false));

    workspace
        .connect_tools(ToolAgent::Antigravity, Path::new("/opt/owo git agent"))
        .await
        .unwrap();
    assert_eq!(
        antigravity(&workspace).await,
        (true, true, Some(600), false)
    );
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("\"other\": { \"command\": \"node\", \"args\": [\"a.js\"] }"));
    assert!(written.contains("\"keep\": 1.50"));
    let parsed: Value = serde_json::from_str(&written).unwrap();
    assert_eq!(
        parsed["mcpServers"]["owo-git-agent"],
        json!({ "command": "/opt/owo git agent", "args": ["mcp"], "timeoutSeconds": 1800 })
    );

    workspace
        .disconnect_tools(ToolAgent::Antigravity)
        .await
        .unwrap();
    assert_eq!(antigravity(&workspace).await, (true, false, None, false));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
}

#[tokio::test]
async fn antigravity_leaves_unreadable_file_and_updates_timeout() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), "missing");
    let file = antigravity_file(home.path());

    // Without a file yet, disconnect creates nothing and connect writes valid JSON.
    workspace
        .disconnect_tools(ToolAgent::Antigravity)
        .await
        .unwrap();
    assert!(!file.exists());
    workspace
        .connect_tools(ToolAgent::Antigravity, Path::new("/opt/owo"))
        .await
        .unwrap();
    assert_eq!(
        antigravity(&workspace).await,
        (true, true, Some(600), false)
    );
    workspace
        .disconnect_tools(ToolAgent::Antigravity)
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{}\n");

    // Unreadable JSON is refused without touching the file.
    let broken = "{\n  // comment\n  \"mcpServers\": {}\n}\n";
    std::fs::write(&file, broken).unwrap();
    assert_eq!(antigravity(&workspace).await, (true, false, None, false));
    let error = workspace
        .connect_tools(ToolAgent::Antigravity, Path::new("/opt/owo"))
        .await
        .unwrap_err();
    assert_eq!(error.code, "skill_settings_unreadable");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
    let error = workspace
        .disconnect_tools(ToolAgent::Antigravity)
        .await
        .unwrap_err();
    assert_eq!(error.code, "skill_settings_unreadable");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);

    // An older entry without timeoutSeconds is hasty (3-minute default minus margin).
    let old = "{\"mcpServers\":{\"owo-git-agent\":{\"command\":\"/old\",\"args\":[\"mcp\"]}}}";
    std::fs::write(&file, old).unwrap();
    assert_eq!(antigravity(&workspace).await, (true, true, Some(170), true));
    workspace.wait_longer(ToolAgent::Antigravity).await.unwrap();
    assert_eq!(
        antigravity(&workspace).await,
        (true, true, Some(600), false)
    );
    let parsed: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(parsed["mcpServers"]["owo-git-agent"]["command"], "/old");
    assert_eq!(
        parsed["mcpServers"]["owo-git-agent"]["timeoutSeconds"],
        1800
    );

    // Negative timeoutSeconds turns limits off.
    let endless =
        "{\"mcpServers\":{\"owo-git-agent\":{\"command\":\"/old\",\"timeoutSeconds\":-1}}}";
    std::fs::write(&file, endless).unwrap();
    assert_eq!(
        antigravity(&workspace).await,
        (true, true, Some(600), false)
    );
}
