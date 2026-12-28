//! The read-only `quotas` tool and the per-agent reserve settings.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use owo_git_engine::ledger::now;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, PlanChange, Program, VisitsChange, Workspace};
use serde_json::{Value, json};

const HOUR: i64 = 3600;

fn script(path: &Path, body: &str) -> PathBuf {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_owned()
}

fn fake_claude(folder: &Path) -> PathBuf {
    script(
        &folder.join("claude"),
        r#"case "$1" in auth) cat "$0.auth";; *) cat "$0.usage";; esac"#,
    )
}

fn set_claude_auth(folder: &Path, body: Value) {
    std::fs::write(folder.join("claude.auth"), body.to_string()).unwrap();
}

fn set_claude_usage(folder: &Path, limits: Value, extra: Value) {
    let answer = json!({
        "type": "assistant",
        "message": { "content": [] },
        "usage_report": { "rate_limits": { "limits": limits, "extra_usage": extra } }
    });
    std::fs::write(folder.join("claude.usage"), format!("{answer}\n")).unwrap();
}

fn signed_in_claude(folder: &Path, used_5h: u8, used_week: u8, reset: i64) {
    let week_reset = rfc3339(now() + 4 * 24 * HOUR);
    set_claude_auth(
        folder,
        json!({ "loggedIn": true, "authMethod": "claude.ai", "subscriptionType": "max" }),
    );
    set_claude_usage(
        folder,
        json!([
            { "kind": "session", "group": "session", "percent": used_5h, "resets_at": rfc3339(reset), "scope": null },
            { "kind": "weekly_scoped", "group": "weekly", "percent": used_week, "resets_at": week_reset,
              "scope": { "model": { "display_name": "Opus" } } },
        ]),
        json!({ "is_enabled": true, "monthly_limit": 5000, "used_credits": 1240, "currency": "USD" }),
    );
}

fn seed_plan(home: &Path, id: &str, checked_at: i64, windows: Value) {
    let path = Home::isolated_in(home).data.join("plans.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let existing: Value = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| json!({ "schema_version": 1, "content": {} }));
    let mut content = existing["content"].as_object().cloned().unwrap_or_default();
    content.insert(
        id.to_owned(),
        json!({ "windows": windows, "checked_at": checked_at }),
    );
    std::fs::write(
        path,
        json!({ "schema_version": 1, "content": content }).to_string(),
    )
    .unwrap();
}

fn seed_pace(home: &Path, id: &str, reset: i64, readings: &[(i64, u8)]) {
    let path = Home::isolated_in(home).data.join("paces.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let readings: Vec<_> = readings
        .iter()
        .map(|(ago, used)| (now() - ago * 60, *used))
        .collect();
    let track = json!({ "minutes": 300, "resets_at": reset, "readings": readings });
    std::fs::write(
        path,
        json!({ "schema_version": 1, "content": { id: [track] } }).to_string(),
    )
    .unwrap();
}

struct World {
    repo: TestRepo,
    home: tempfile::TempDir,
    workspace: Arc<Workspace>,
}

async fn world(claude: &Path, codex: &Path, policy: AiPolicy) -> World {
    let home = tempfile::tempdir().unwrap();
    let repo = TestRepo::new();
    let workspace = Workspace::open(Home::isolated_in(home.path()))
        .unwrap()
        .with_agents(claude, codex);
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = policy;
    workspace.update(entry).unwrap();
    World {
        repo,
        home,
        workspace: Arc::new(workspace),
    }
}

async fn open_in(home: &Path, claude: &Path, codex: &Path, repo: &TestRepo) -> Arc<Workspace> {
    let workspace = Workspace::open(Home::isolated_in(home))
        .unwrap()
        .with_agents(claude, codex);
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = AiPolicy::Allow;
    workspace.update(entry).unwrap();
    Arc::new(workspace)
}

async fn ask(workspace: &Arc<Workspace>, repo: &TestRepo) -> Result<Value, &'static str> {
    let caller = Caller::Outside(Visitor::new("one", "claude-code", ""));
    let text = workspace
        .use_tool(&caller, "quotas", &json!({ "folder": repo.path }))
        .await
        .map_err(|error| error.code)?;
    Ok(serde_json::from_str(&text).unwrap())
}

#[tokio::test]
async fn keep_defaults_partial_updates_and_bounds() {
    let home = tempfile::tempdir().unwrap();
    let claude = fake_claude(home.path());
    signed_in_claude(home.path(), 88, 95, now() + 3 * HOUR);
    let world = world(&claude, Path::new("/no/codex"), AiPolicy::Allow).await;
    let views = world.workspace.plans(false).await.unwrap();
    let view = views.iter().find(|p| p.agent == Program::Claude).unwrap();
    assert_eq!((view.keep_session, view.keep_week), (10, 5));
    assert!(
        !Home::isolated_in(world.home.path())
            .data
            .join("plans.more.json")
            .exists()
    );

    // Partial update keeps threshold and the other reserve intact.
    let warn = PlanChange {
        watched: Some(true),
        threshold: Some(30),
        ..PlanChange::default()
    };
    world
        .workspace
        .change_plan(Program::Claude, &warn)
        .await
        .unwrap();
    let only_session = PlanChange {
        keep_session: Some(0),
        ..PlanChange::default()
    };
    let changed = world
        .workspace
        .change_plan(Program::Claude, &only_session)
        .await
        .unwrap();
    assert_eq!((changed.watched, changed.threshold), (true, 30));
    assert_eq!((changed.keep_session, changed.keep_week), (0, 5));

    // Setting back to default clears it from plans.more.json.
    let back = PlanChange {
        keep_session: Some(10),
        ..PlanChange::default()
    };
    let changed = world
        .workspace
        .change_plan(Program::Claude, &back)
        .await
        .unwrap();
    assert_eq!((changed.keep_session, changed.keep_week), (10, 5));
    let more = Home::isolated_in(world.home.path())
        .data
        .join("plans.more.json");
    let more_text = std::fs::read_to_string(more).unwrap();
    assert!(!more_text.contains("keep_session") && !more_text.contains("keep_week"));

    for bad in [
        PlanChange {
            keep_session: Some(91),
            ..PlanChange::default()
        },
        PlanChange {
            keep_week: Some(91),
            ..PlanChange::default()
        },
    ] {
        let error = world
            .workspace
            .change_plan(Program::Claude, &bad)
            .await
            .unwrap_err();
        assert_eq!(error.code, "bad_request");
    }
}

#[tokio::test]
async fn reports_both_agents_without_private_fields_and_skips_keep_for_other_lengths() {
    let home = tempfile::tempdir().unwrap();
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let claude = fake_claude(home.path());
    let reset = now() + 2 * HOUR;
    signed_in_claude(home.path(), 88, 72, reset);
    let repo = TestRepo::new();
    seed_pace(home.path(), "claude", reset, &[(60, 30), (30, 50)]);
    let workspace = open_in(home.path(), &claude, &agents.join("codex"), &repo).await;
    workspace.plans(true).await.unwrap();
    let answer = ask(&workspace, &repo).await.unwrap();
    let rows = answer.as_array().unwrap();
    assert_eq!(rows.len(), 2, "{answer}");
    let text = answer.to_string();
    for secret in ["email", "example.com", "credits", "readings", "1240", "USD"] {
        assert!(!text.contains(secret), "{secret} leaked in {text}");
    }
    let claude_row = rows.iter().find(|r| r["name"] == "Claude Code").unwrap();
    assert_eq!(claude_row["state"], "ok");
    assert_eq!(claude_row["stops_tasks"], true);
    assert_eq!(claude_row["stops_terminal"], false);
    assert!(claude_row["read_at"].as_str().unwrap().ends_with('Z'));
    let limits = claude_row["limits"].as_array().unwrap();
    assert_eq!(limits[0]["length"], "5h");
    assert_eq!(limits[0]["left_percent"], 12);
    assert_eq!(limits[0]["lasts"], "runs_out_early");
    assert_eq!(limits[0]["keep"], 10);
    assert_eq!(limits[0]["reached"], false);
    assert!(limits[0]["resets_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(limits[1]["length"], "week");
    assert_eq!(limits[1]["scope"], "Opus");
    assert_eq!(limits[1]["left_percent"], 28);
    assert_eq!(limits[1]["keep"], 5);
    assert_eq!(limits[1]["reached"], false);

    // A 30-day limit omits `keep` and `reached`.
    let codex_month = home.path().join("codex-month");
    let body = format!(
        "#!/usr/bin/env python3\nimport json, sys\nfor line in sys.stdin:\n    msg = json.loads(line)\n    m = msg.get('method')\n    if m == 'initialize': print(json.dumps({{'id': msg['id'], 'result': {{}}}}), flush=True)\n    elif m == 'account/read': print(json.dumps({{'id': msg['id'], 'result': {{'account': {{'type': 'chatgpt', 'email': 'me@example.com'}}}}}}), flush=True)\n    elif m == 'account/rateLimits/read': print(json.dumps({{'id': msg['id'], 'result': {{'rateLimits': {{'primary': {{'usedPercent': 95, 'windowDurationMins': 43200, 'resetsAt': {reset}}}, 'secondary': None}}}}}}), flush=True)\n"
    );
    std::fs::write(&codex_month, body).unwrap();
    std::fs::set_permissions(&codex_month, std::fs::Permissions::from_mode(0o755)).unwrap();
    let other_home = tempfile::tempdir().unwrap();
    let other = open_in(
        other_home.path(),
        Path::new("/no/claude"),
        &codex_month,
        &repo,
    )
    .await;
    other.plans(true).await.unwrap();
    let rows = ask(&other, &repo).await.unwrap();
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "Codex");
    let limit = &rows[0]["limits"][0];
    assert_eq!(limit["length"], "30d");
    assert!(limit.get("keep").is_none() && limit.get("reached").is_none());
    assert!(!rows[0].to_string().contains("example.com"));
}

#[tokio::test]
async fn reports_unclear_signed_out_and_not_subscription_without_zero() {
    let home = tempfile::tempdir().unwrap();
    let claude = fake_claude(home.path());
    let repo = TestRepo::new();
    let workspace = open_in(home.path(), &claude, Path::new("/no/codex"), &repo).await;
    // Never checked yet: unclear, and does not start Claude Code.
    let rows = ask(&workspace, &repo).await.unwrap();
    assert_eq!(rows[0]["name"], "Claude Code");
    assert_eq!(rows[0]["state"], "unclear");
    assert_eq!(rows[0]["why"], "never_read");
    assert!(rows[0].get("limits").is_none());

    set_claude_auth(home.path(), json!({ "loggedIn": false }));
    set_claude_usage(home.path(), json!([]), Value::Null);
    workspace.plans(true).await.unwrap();
    let rows = ask(&workspace, &repo).await.unwrap();
    assert_eq!(rows[0]["state"], "signed_out");
    assert!(rows[0].get("limits").is_none());

    set_claude_auth(
        home.path(),
        json!({ "loggedIn": true, "authMethod": "api_key" }),
    );
    workspace.plans(true).await.unwrap();
    let rows = ask(&workspace, &repo).await.unwrap();
    assert_eq!(rows[0]["state"], "not_subscription");
    assert!(rows[0].get("limits").is_none());
}

#[tokio::test]
async fn unreadable_keeps_old_reading_and_concurrent_calls_ask_once() {
    let home = tempfile::tempdir().unwrap();
    let count = home.path().join("calls");
    let claude = script(
        &home.path().join("claude"),
        &format!(
            r#"echo x >> "{}"
case "$1" in auth) echo '{{"loggedIn":true,"authMethod":"claude.ai"}}';; *) exit 1;; esac"#,
            count.display()
        ),
    );
    let repo = TestRepo::new();
    let reset = now() + 2 * HOUR;
    let old_time = now() - 20 * 60;
    seed_plan(
        home.path(),
        "claude",
        old_time,
        json!([{ "minutes": 300, "scope": null, "used": 80, "resets_at": reset }]),
    );
    let workspace = open_in(home.path(), &claude, Path::new("/no/codex"), &repo).await;
    let (first, second) = tokio::join!(ask(&workspace, &repo), ask(&workspace, &repo));
    for rows in [first.unwrap(), second.unwrap()] {
        assert_eq!(rows[0]["state"], "stale");
        assert_eq!(rows[0]["why"], "read_failed");
        assert_eq!(rows[0]["read_at"], rfc3339(old_time));
        assert_eq!(rows[0]["limits"][0]["left_percent"], 20);
    }
    let asked = std::fs::read_to_string(&count).unwrap().lines().count();
    // Once for `auth` and once for `/usage`, never doubled by the second caller.
    assert_eq!(asked, 2, "asked {asked} times");

    // Slow agent times out and returns cached reading with `why: "slow"`.
    let slow_home = tempfile::tempdir().unwrap();
    let slow_claude = script(&slow_home.path().join("claude"), "exec sleep 60");
    seed_plan(
        slow_home.path(),
        "claude",
        old_time,
        json!([{ "minutes": 300, "scope": null, "used": 55, "resets_at": reset }]),
    );
    let slow_ws = open_in(
        slow_home.path(),
        &slow_claude,
        Path::new("/no/codex"),
        &repo,
    )
    .await;
    let rows = ask(&slow_ws, &repo).await.unwrap();
    assert_eq!(rows[0]["state"], "stale");
    assert_eq!(rows[0]["why"], "slow");
    assert_eq!(rows[0]["read_at"], rfc3339(old_time));
    assert_eq!(rows[0]["limits"][0]["left_percent"], 45);
}

#[tokio::test]
async fn answers_in_every_folder_unless_paused() {
    let home = tempfile::tempdir().unwrap();
    let claude = fake_claude(home.path());
    signed_in_claude(home.path(), 10, 10, now() + 3 * HOUR);
    let world = world(&claude, Path::new("/no/codex"), AiPolicy::LocalOnly).await;
    world.workspace.plans(true).await.unwrap();
    let caller = Caller::Outside(Visitor::new("one", "claude-code", ""));
    let uses = async |tool: &str, folder: &Path| {
        let input = json!({ "folder": folder });
        let answer = world.workspace.use_tool(&caller, tool, &input).await;
        answer.map_err(|error| error.code)
    };

    // They say nothing about the project, and need none.
    let nowhere = home.path();
    for folder in [&world.repo.path, nowhere] {
        let rows: Value = serde_json::from_str(&uses("quotas", folder).await.unwrap()).unwrap();
        assert_eq!(rows[0]["limits"][0]["left_percent"], 90);
    }
    // Everything else is as closed as before.
    let board = uses("board", &world.repo.path).await;
    assert_eq!(board, Err("ai_local_only"));
    assert_eq!(uses("board", nowhere).await, Err("unknown_project"));

    let lines = world.workspace.visits().visits;
    let quotas = lines.last().unwrap();
    assert_eq!((quotas.tool, quotas.count), (Some("quotas"), 2));
    assert_eq!((quotas.refused, quotas.failed), (None, 0));
    assert!(quotas.project.is_none() && quotas.elsewhere.is_none());

    let pause = VisitsChange {
        paused: Some(true),
        shown: None,
    };
    world.workspace.change_visits(pause).unwrap();
    assert_eq!(uses("quotas", nowhere).await, Err("agents_paused"));
}
