//! Whether the limits of a subscription last until they come back.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use owo_git_domain::board::Agent;
use owo_git_domain::pace::{Mood, Outlook, Why};
use owo_git_domain::time::rfc3339;
use owo_git_engine::ledger::now;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use serde_json::{Value, json};

const HOUR: i64 = 3600;

/// Answers with what the file beside it says.
fn agent(folder: &Path) -> std::path::PathBuf {
    let program = folder.join("claude");
    let script = "#!/bin/sh\ncase \"$1\" in auth) echo '{\"loggedIn\":true,\"authMethod\":\"claude.ai\"}';; *) cat \"$0.says\";; esac\n";
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    program
}

fn says(folder: &Path, percent: u8, resets_at: i64) {
    let limit = json!({ "kind": "session", "percent": percent, "resets_at": rfc3339(resets_at), "scope": null });
    let answer = json!({ "type": "assistant", "message": { "content": [] }, "usage_report": { "rate_limits": { "limits": [limit] } } });
    std::fs::write(folder.join("claude.says"), format!("{answer}\n")).unwrap();
}

fn open(folder: &Path) -> Workspace {
    let workspace = Workspace::open(Home::isolated_in(folder)).unwrap();
    workspace.with_agents(&agent(folder), Path::new("/no/codex"))
}

async fn outlook(workspace: &Workspace) -> Outlook {
    let plans = workspace.plans(true).await.unwrap();
    let plan = plans.into_iter().find(|plan| plan.agent == Agent::Claude);
    plan.unwrap().windows.remove(0).pace
}

fn file(folder: &Path) -> std::path::PathBuf {
    Home::isolated_in(folder).data.join("paces.json")
}

/// As if it had been read before, this many minutes ago.
fn read_before(folder: &Path, resets_at: i64, readings: &[(i64, u8)]) {
    let readings: Vec<_> = readings
        .iter()
        .map(|(ago, used)| (now() - ago * 60, *used))
        .collect();
    let track = json!({ "minutes": 300, "resets_at": resets_at, "readings": readings });
    let path = file(folder);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        path,
        json!({ "schema_version": 1, "content": { "claude": [track] } }).to_string(),
    )
    .unwrap();
}

#[tokio::test]
async fn readings_become_a_forecast_and_survive_a_restart() {
    let home = tempfile::tempdir().unwrap();
    let reset = now() + 2 * HOUR;
    says(home.path(), 60, reset);
    let workspace = open(home.path());
    let first = outlook(&workspace).await;
    assert_eq!((first.mood, first.why), (Mood::Unclear, Some(Why::Few)));
    drop(workspace);

    read_before(home.path(), reset, &[(60, 30), (30, 45)]);
    let workspace = open(home.path());
    let found = outlook(&workspace).await;
    assert_eq!(found.mood, Mood::Short, "{found:?}");
    assert_eq!(found.readings.len(), 3);
    // Thirty an hour, so the rest is enough for 80 minutes.
    let left = found.runs_out_at.unwrap() - now();
    assert!((left - 80 * 60).abs() < 5 * 60, "{left}");

    // It gets a little calmer, which is not the end of the alarm at once.
    let kept: Value = serde_json::from_slice(&std::fs::read(file(home.path())).unwrap()).unwrap();
    assert_eq!(kept["content"]["claude"][0]["mood"], "short");
    // Times and percent, and nothing else about the person.
    let mut names: Vec<_> = kept["content"]["claude"][0]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "broken",
            "minutes",
            "mood",
            "readings",
            "resets_at",
            "scope"
        ]
    );
}

#[tokio::test]
async fn after_the_reset_it_begins_anew() {
    let home = tempfile::tempdir().unwrap();
    read_before(home.path(), now() - 60, &[(120, 60), (30, 99)]);
    says(home.path(), 2, now() + 5 * HOUR - 60);
    let found = outlook(&open(home.path())).await;
    assert_eq!((found.mood, found.why), (Mood::Unclear, Some(Why::New)));
    assert_eq!(found.readings.len(), 1);
}

#[tokio::test]
async fn damaged_readings_do_not_keep_the_program_from_starting() {
    let home = tempfile::tempdir().unwrap();
    let path = file(home.path());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ half").unwrap();
    says(home.path(), 100, now() + HOUR);
    let found = outlook(&open(home.path())).await;
    assert_eq!(found.mood, Mood::Empty);
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"claude\"")
    );
}
