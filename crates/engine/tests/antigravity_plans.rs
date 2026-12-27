//! Antigravity subscription limits, caching, exit-1 handling, and the `quotas` tool.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "antigravity_plans/tier.rs"]
mod tier;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use owo_git_engine::ledger::now;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, PlanChange, Program, Workspace};
use serde_json::{Value, json};

const HOUR: i64 = 3600;

fn script(path: &Path, body: &str) -> PathBuf {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_owned()
}

fn real_like_usage(reset_5h: i64, reset_week: i64) -> String {
    json!({
        "status": "SUCCESS",
        "command": {
            "name": "usage",
            "data": {
                "groups": [
                    {
                        "name": "Gemini Models",
                        "buckets": [
                            { "id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.8488943576812744, "reset_time": rfc3339(reset_week) },
                            { "id": "gemini-5h", "window": "5h", "remaining_fraction": 0.9438368678092957, "reset_time": rfc3339(reset_5h) }
                        ]
                    },
                    {
                        "name": "Claude and GPT models",
                        "buckets": [
                            { "id": "3p-weekly", "window": "weekly", "remaining_fraction": 1 },
                            { "id": "3p-5h", "window": "5h", "remaining_fraction": 1 }
                        ]
                    }
                ]
            }
        }
    })
    .to_string()
}

async fn open(home: &Path, agy: &Path, repo: &TestRepo) -> Arc<Workspace> {
    let workspace = Workspace::open(Home::isolated_in(home))
        .unwrap()
        .with_agents(Path::new("/no/claude"), Path::new("/no/codex"))
        .with_antigravity(agy);
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = AiPolicy::Allow;
    workspace.update(entry).unwrap();
    Arc::new(workspace)
}

async fn ask(workspace: &Arc<Workspace>, repo: &TestRepo) -> Value {
    let caller = Caller::Outside(Visitor::new("one", "antigravity-client", ""));
    let text = workspace
        .use_tool(&caller, "quotas", &json!({ "folder": repo.path }))
        .await
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn missing_binary_is_not_installed_and_omitted_from_quotas() {
    let home = tempfile::tempdir().unwrap();
    let repo = TestRepo::new();
    let workspace = open(home.path(), Path::new("/no/antigravity"), &repo).await;
    let before = workspace.plans(false).await.unwrap();
    let view = before
        .iter()
        .find(|plan| plan.agent == Program::Antigravity)
        .unwrap();
    assert!(!view.installed);
    assert!(view.error.is_none());

    let after = workspace.plans(true).await.unwrap();
    let view = after
        .iter()
        .find(|plan| plan.agent == Program::Antigravity)
        .unwrap();
    assert!(!view.installed);
    assert!(view.error.is_none());
    assert_eq!(ask(&workspace, &repo).await, json!([]));
    assert!(!home.path().join("antigravity-tier").exists());
}

#[tokio::test]
async fn reads_by_group_caches_ten_minutes_and_keeps_old_on_exit_one() {
    let home = tempfile::tempdir().unwrap();
    let repo = TestRepo::new();
    let calls = home.path().join("calls");
    let answer = home.path().join("answer.json");
    let agy = script(
        &home.path().join("agy"),
        &format!(
            "if [ \"$1\" != usage ]; then exit 1; fi\necho x >> \"{}\"\nif [ -e \"{}.fail\" ]; then echo 'signed out' >&2; exit 1; fi\ncat \"{}\"",
            calls.display(),
            answer.display(),
            answer.display()
        ),
    );
    let reset_5h = now() + 3 * HOUR;
    let reset_week = now() + 4 * 24 * HOUR;
    std::fs::write(&answer, real_like_usage(reset_5h, reset_week)).unwrap();

    let workspace = open(home.path(), &agy, &repo).await;
    // Never checked yet: does not start agy on plans(false) or quotas.
    let initial = ask(&workspace, &repo).await;
    assert_eq!(initial.as_array().unwrap().len(), 1);
    assert_eq!(initial[0]["name"], "Antigravity");
    assert_eq!(initial[0]["state"], "unclear");
    assert_eq!(initial[0]["why"], "never_read");
    assert!(!calls.exists());

    // First explicit refresh reads all four windows across two groups.
    let plans = workspace.plans(true).await.unwrap();
    let view = plans
        .iter()
        .find(|plan| plan.agent == Program::Antigravity)
        .unwrap();
    assert!(view.installed && view.signed_in && view.subscription);
    assert_eq!((view.kind.as_deref(), view.credits.as_ref()), (None, None));
    assert_eq!((view.keep_session, view.keep_week), (10, 5));
    assert_eq!(view.windows.len(), 4);
    assert_eq!(std::fs::read_to_string(&calls).unwrap().lines().count(), 1);

    // Within 10 minutes, plans(false) and quotas do not start agy again.
    let updated = workspace
        .change_plan(
            Program::Antigravity,
            &PlanChange {
                keep_session: Some(90),
                keep_week: Some(20),
                ..PlanChange::default()
            },
        )
        .await
        .unwrap();
    assert_eq!((updated.keep_session, updated.keep_week), (90, 20));
    let rows = ask(&workspace, &repo).await;
    assert_eq!(std::fs::read_to_string(&calls).unwrap().lines().count(), 1);
    assert_eq!(rows[0]["name"], "Antigravity");
    assert_eq!(rows[0]["state"], "ok");
    let limits = rows[0]["limits"].as_array().unwrap();
    assert_eq!(limits.len(), 4);
    let gemini_5h = limits
        .iter()
        .find(|row| row["scope"] == "Gemini Models" && row["length"] == "5h")
        .unwrap();
    assert_eq!(gemini_5h["left_percent"], 94);
    assert_eq!(gemini_5h["keep"], 90);
    assert_eq!(gemini_5h["reached"], false);
    let gemini_week = limits
        .iter()
        .find(|row| row["scope"] == "Gemini Models" && row["length"] == "week")
        .unwrap();
    assert_eq!(gemini_week["left_percent"], 84);
    assert_eq!(gemini_week["keep"], 20);
    assert_eq!(gemini_week["reached"], false);
    let third_party = limits
        .iter()
        .find(|row| row["scope"] == "Claude and GPT models" && row["length"] == "5h")
        .unwrap();
    assert_eq!(third_party["left_percent"], 100);
    assert!(third_party.get("resets_at").is_none());

    // Exiting 1 keeps old windows and surfaces `agent_failed` / stale.
    std::fs::write(format!("{}.fail", answer.display()), "").unwrap();
    let failed = workspace.plans(true).await.unwrap();
    let view = failed
        .iter()
        .find(|plan| plan.agent == Program::Antigravity)
        .unwrap();
    assert_eq!(view.error, Some("agent_failed"));
    assert_eq!(view.windows.len(), 4);
    let stale = ask(&workspace, &repo).await;
    assert_eq!(stale[0]["state"], "stale");
    assert_eq!(stale[0]["why"], "read_failed");
    assert_eq!(stale[0]["limits"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn exit_one_without_history_reports_unreadable_not_zero() {
    let home = tempfile::tempdir().unwrap();
    let repo = TestRepo::new();
    let agy = script(
        &home.path().join("agy"),
        "if [ \"$1\" = acp ]; then touch ran-acp; fi\necho 'not signed in' >&2\nexit 1",
    );
    let workspace = open(home.path(), &agy, &repo).await;
    let plans = workspace.plans(true).await.unwrap();
    let view = plans
        .iter()
        .find(|plan| plan.agent == Program::Antigravity)
        .unwrap();
    assert!(view.installed);
    assert_eq!(view.error, Some("agent_failed"));
    assert!(view.windows.is_empty());
    let rows = ask(&workspace, &repo).await;
    assert_eq!(rows[0]["name"], "Antigravity");
    assert_eq!(rows[0]["state"], "unreadable");
    assert_eq!(rows[0]["why"], "read_failed");
    assert!(rows[0].get("limits").is_none());
    assert!(!home.path().join("antigravity-tier").exists());
}
