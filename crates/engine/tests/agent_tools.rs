//! The tools of this program for agents of the user.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, Workspace, explain};
use serde_json::json;

#[tokio::test]
async fn tools_see_only_the_project_they_are_used_in() {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let mut entry = workspace.add(&repo.path).await.unwrap();
    assert!(workspace.task_caller("").is_none());
    let user = Caller::Outside(Visitor::default());
    let here = json!({ "folder": repo.path });
    entry.ai_policy = AiPolicy::LocalOnly;
    workspace.update(entry.clone()).unwrap();
    let refused = workspace.use_tool(&user, "project_status", &here).await;
    assert_eq!(refused.unwrap_err().code, "ai_local_only");
    assert!(workspace.requests(None).await.reads.is_empty());
    entry.ai_policy = AiPolicy::Allow;
    workspace.update(entry).unwrap();
    let status = workspace
        .use_tool(&user, "project_status", &here)
        .await
        .unwrap();
    assert!(status.contains("\"branch\": \"main\""), "{status}");
    let elsewhere = json!({ "folder": "/" });
    let error = workspace
        .use_tool(&user, "board", &elsewhere)
        .await
        .unwrap_err();
    assert_eq!(error.code, "unknown_project");
    // A wrong call says what to repair.
    let wrong = |name: &'static str, input: serde_json::Value| {
        let workspace = &workspace;
        async move {
            let answer = workspace
                .use_tool(&Caller::Outside(Visitor::default()), name, &input)
                .await;
            explain(&answer.unwrap_err())
        }
    };
    let missing = wrong("preview_integration", here.clone()).await;
    assert!(missing.contains("\"source\" is missing"), "{missing}");
    let unknown = wrong("merge", here.clone()).await;
    assert!(unknown.contains("no tool \"merge\", only"), "{unknown}");
    // Without a conflict there are no two sides.
    let calm = workspace.use_tool(&user, "conflicts", &here).await;
    let calm: serde_json::Value = serde_json::from_str(&calm.unwrap()).unwrap();
    assert_eq!(calm, json!({ "operation": null, "files": [] }));
    // Only an agent with a task may ask for a permission.
    assert!(workspace.use_tool(&user, "approve", &here).await.is_err());
}

#[tokio::test]
async fn outside_agents_resolve_paths_after_consent() {
    let repo = TestRepo::new();
    repo.write("src/main.rs", "first version\n");
    repo.write("src/other.rs", "other change\n");
    repo.commit("add source");
    repo.write("docs/help.md", "manual\n");
    repo.commit("help");
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let mut entry = workspace.add(&repo.path).await.unwrap();
    let user = Caller::Outside(Visitor::default());
    let ask = async |tool: &str, mut input: serde_json::Value| {
        input["folder"] = json!(repo.path);
        workspace.use_tool(&user, tool, &input).await
    };
    entry.ai_policy = AiPolicy::LocalOnly;
    workspace.update(entry.clone()).unwrap();
    let blocked = ask("line_history", json!({"file":"../x"}))
        .await
        .unwrap_err();
    assert_eq!(blocked.code, "ai_local_only");
    entry.ai_policy = AiPolicy::Allow;
    workspace.update(entry).unwrap();
    let lines = ask("line_history", json!({"file_path": " `MAIN.rs` "}))
        .await
        .unwrap();
    assert!(lines.contains("1\tfirst version"));
    let commits = ask("commits", json!({"filepath":r".\SRC\main.rs"}))
        .await
        .unwrap();
    assert!(commits.starts_with("1 commits:") && commits.contains("add source"));
    let shown = ask(
        "show_commit",
        json!({"commit":"HEAD~1", "filename":"/src/MAIN.rs"}),
    )
    .await
    .unwrap();
    assert!(shown.contains("+first version") && !shown.contains("+other change"));
    let sizes = ask("disk_usage", json!({"file": "`./SRC/`"}))
        .await
        .unwrap();
    assert!(sizes.starts_with("src: "), "{sizes}");
    for (name, path) in [
        ("commits", "../file.txt"),
        ("show_commit", ".git/config"),
        ("line_history", ".ENV"),
    ] {
        assert!(
            ask(name, json!({"commit":"HEAD", "file":path}))
                .await
                .is_err()
        );
    }
}
