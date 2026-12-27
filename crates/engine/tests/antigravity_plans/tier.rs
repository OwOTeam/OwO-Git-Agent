use std::path::Path;
use std::process::Command;
use std::time::Duration;

use owo_git_engine::hidden::hide;
use owo_git_engine::ledger::now;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{PlanChange, PlanView, Program, Workspace};
use serde_json::Value;

fn open(home: &Path) -> Workspace {
    let agy = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/antigravity");
    Workspace::open(Home::isolated_in(home))
        .unwrap()
        .with_agents(Path::new("/no/claude"), Path::new("/no/codex"))
        .with_antigravity(&agy)
}

async fn view(workspace: &Workspace, refresh: bool) -> PlanView {
    workspace
        .plans(refresh)
        .await
        .unwrap()
        .into_iter()
        .find(|view| view.agent == Program::Antigravity)
        .unwrap()
}

async fn wait_for_kind(workspace: &Workspace) -> String {
    wait(Duration::from_secs(5), async || {
        view(workspace, false).await.kind
    })
    .await
}

async fn wait<T>(limit: Duration, mut check: impl AsyncFnMut() -> Option<T>) -> T {
    tokio::time::timeout(limit, async {
        loop {
            if let Some(value) = check().await {
                return value;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("test condition did not occur"))
}

fn calls(home: &Path) -> Vec<Value> {
    std::fs::read_to_string(home.join("antigravity-tier/acp-calls"))
        .unwrap_or_default()
        .lines()
        .take_while(|line| line.ends_with('}'))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn methods(calls: &[Value]) -> Vec<&str> {
    calls
        .iter()
        .map(|call| call["method"].as_str().unwrap())
        .collect()
}

fn set_mode(home: &Path, mode: &str) {
    let folder = home.join("antigravity-tier");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("acp-mode"), mode).unwrap();
}

fn age_tier(home: &Path, seconds: i64) {
    let more = home.join("plans.more.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&more).unwrap()).unwrap();
    saved["content"]["antigravity"]["tier"]["asked_at"] = (now() - seconds).into();
    std::fs::write(more, serde_json::to_vec(&saved).unwrap()).unwrap();
}

#[tokio::test]
async fn caches_and_restores_the_tier_then_resumes_the_same_session() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path();
    let workspace = open(folder);
    let first = view(&workspace, true).await;
    assert_eq!(first.windows.len(), 4);
    let original = std::fs::read(folder.join("plans.json")).unwrap();
    assert_eq!(wait_for_kind(&workspace).await, "Google AI Pro");
    assert_eq!(std::fs::read(folder.join("plans.json")).unwrap(), original);
    let began = calls(folder);
    assert_eq!(
        methods(&began),
        ["acp", "initialize", "session/new", "session/close"]
    );
    assert_eq!(began[0]["cwd"], began[2]["params"]["cwd"]);
    assert_eq!(began[3]["params"]["sessionId"], "the-test-session");
    let other = workspace
        .change_plan(
            Program::Antigravity,
            &PlanChange {
                keep_week: Some(11),
                ..PlanChange::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(other.kind.as_deref(), Some("Google AI Pro"));
    for refresh in [false, false, true] {
        assert_eq!(
            view(&workspace, refresh).await.kind.as_deref(),
            Some("Google AI Pro")
        );
    }
    drop(workspace);
    let reopened = open(folder);
    let found = view(&reopened, false).await;
    assert_eq!(found.kind.as_deref(), Some("Google AI Pro"));
    assert_eq!(found.keep_week, 11);
    assert_eq!(calls(folder), began);
    drop(reopened);

    age_tier(folder, 11 * 60);
    std::fs::write(folder.join("antigravity-tier/tier-name"), "Google AI Ultra").unwrap();
    let reopened = open(folder);
    assert_eq!(
        view(&reopened, false).await.kind.as_deref(),
        Some("Google AI Pro")
    );
    assert_eq!(calls(folder), began);
    view(&reopened, true).await;
    wait(Duration::from_secs(5), async || {
        (view(&reopened, false).await.kind.as_deref() == Some("Google AI Ultra")).then_some(())
    })
    .await;
    let resumed = calls(folder);
    assert_eq!(
        methods(&resumed[began.len()..]),
        ["acp", "initialize", "session/resume", "session/close"]
    );
    assert_eq!(
        resumed[began.len() + 2]["params"]["sessionId"],
        began[3]["params"]["sessionId"]
    );
    drop(reopened);

    age_tier(folder, 25 * 60 * 60);
    set_mode(folder, "cannot resume");
    let dirty = format!(
        "  Go\u{7}ogle\nAI\u{202e}\tPlus \u{2066}{} ",
        "长".repeat(45)
    );
    std::fs::write(folder.join("antigravity-tier/tier-name"), dirty).unwrap();
    let reopened = open(folder);
    view(&reopened, false).await;
    let name = wait(Duration::from_secs(5), async || {
        view(&reopened, false)
            .await
            .kind
            .filter(|name| name.starts_with("Google AI Plus "))
    })
    .await;
    assert_eq!(name.chars().count(), 40);
    assert!(name.ends_with('…'));
    assert!(!name.contains(['\n', '\t', '\u{7}', '\u{202e}', '\u{2066}']));
    let fallback = calls(folder);
    drop(reopened);

    // One time without an answer does not take the name away for a whole day.
    age_tier(folder, 25 * 60 * 60);
    set_mode(folder, "no tier");
    let reopened = open(folder);
    view(&reopened, false).await;
    let asked = fallback.len() + 2;
    wait(Duration::from_secs(5), async || {
        (calls(folder).len() >= asked).then_some(())
    })
    .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(view(&reopened, false).await.kind, Some(name));
    assert_eq!(
        methods(&fallback[resumed.len()..]),
        [
            "acp",
            "initialize",
            "session/resume",
            "session/new",
            "session/close"
        ]
    );
}

#[tokio::test]
async fn unsuccessful_usage_never_starts_acp_and_exit_one_forgets_the_tier() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path();
    let workspace = open(folder);
    let usage = folder.join("usage-antigravity");
    std::fs::write(&usage, "bad usage").unwrap();
    assert_eq!(view(&workspace, true).await.error, Some("agent_failed"));
    assert!(!folder.join("antigravity-tier").exists());
    std::fs::remove_file(usage).unwrap();
    view(&workspace, true).await;
    wait_for_kind(&workspace).await;
    let began = calls(folder);

    let signed_out = folder.join("signed-out-antigravity");
    std::fs::write(&signed_out, "").unwrap();
    let failed = view(&workspace, true).await;
    assert_eq!(failed.error, Some("agent_failed"));
    assert!(failed.kind.is_none());
    assert_eq!(failed.windows.len(), 4);
    assert_eq!(calls(folder), began);
    drop(workspace);

    let reopened = open(folder);
    assert!(view(&reopened, false).await.kind.is_none());
    assert_eq!(calls(folder), began);
    std::fs::remove_file(signed_out).unwrap();
    view(&reopened, true).await;
    assert_eq!(wait_for_kind(&reopened).await, "Google AI Pro");
    assert_eq!(
        methods(&calls(folder)[began.len()..]),
        ["acp", "initialize", "session/new", "session/close"]
    );
}

fn running(pid: u64) -> bool {
    let mut ps = Command::new("ps");
    let status = hide(&mut ps)
        .args(["-p", &pid.to_string(), "-o", "stat="])
        .output()
        .unwrap();
    status.status.success()
        && !String::from_utf8_lossy(&status.stdout)
            .trim()
            .starts_with('Z')
}

async fn without_tier(mode: &str) {
    let home = tempfile::tempdir().unwrap();
    set_mode(home.path(), mode);
    let workspace = open(home.path());
    // Even when the ACP child takes the whole time limit, both quota reads
    // finish while it is still running.
    let (a, b) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(view(&workspace, true), view(&workspace, true))
    })
    .await
    .unwrap();
    for row in [a, b] {
        assert_eq!(row.windows.len(), 4);
        assert!(row.kind.is_none() && row.error.is_none());
    }
    let expected = if mode == "no tier" { 2 } else { 3 };
    let calls = wait(Duration::from_secs(5), async || {
        let calls = calls(home.path());
        (calls.len() >= expected).then_some(calls)
    })
    .await;
    let stopped = || {
        calls
            .iter()
            .filter_map(|call| call["pid"].as_u64())
            .all(|pid| !running(pid))
    };
    wait(Duration::from_secs(23), async || stopped().then_some(())).await;
    let row = view(&workspace, false).await;
    assert!(row.kind.is_none() && row.error.is_none());
    let read = self::calls(home.path());
    let expected_methods = if mode == "no tier" {
        &["acp", "initialize"][..]
    } else {
        &["acp", "initialize", "child"][..]
    };
    assert_eq!(methods(&read), expected_methods);
}

#[tokio::test]
async fn a_missing_capability_or_bad_response_leaves_the_quota_available() {
    without_tier("no tier").await;
    without_tier("garbage").await;
}

#[tokio::test]
async fn a_timed_out_query_leaves_the_quota_available_and_kills_its_children() {
    without_tier("timeout").await;
}
