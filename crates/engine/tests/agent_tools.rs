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
    // Nobody has decided yet, which is not the same as a no.
    for (policy, code) in [
        (AiPolicy::Ask, "ai_consent_needed"),
        (AiPolicy::LocalOnly, "ai_local_only"),
    ] {
        entry.ai_policy = policy;
        workspace.update(entry.clone()).unwrap();
        let refused = workspace.use_tool(&user, "project_status", &here).await;
        assert_eq!(refused.unwrap_err().code, code);
    }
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
