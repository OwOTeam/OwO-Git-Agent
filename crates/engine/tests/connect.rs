//! Giving the tools of this program to the agents of the user, with stand-ins.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::path::Path;

use owo_git_domain::board::Agent;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

fn open(home: &Path, claude: &str) -> Workspace {
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    workspace.with_agents(&agents.join(claude), &agents.join("codex"))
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
    assert_eq!(
        entry,
        "mcp add --scope user owo-git-agent -- /opt/owo git agent mcp"
    );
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
