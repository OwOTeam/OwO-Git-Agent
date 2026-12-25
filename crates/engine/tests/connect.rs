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
    assert!(workspace.wait_longer(Agent::Claude).await.is_err());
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
