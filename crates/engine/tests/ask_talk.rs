//! FR-203. The stand-ins check the exact protocol, never touch a real agent.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[path = "ask_talk/above.rs"]
mod above;
mod common;
#[path = "ask_talk/context.rs"]
mod context;
#[path = "ask_talk/history.rs"]
mod history;
#[path = "ask_talk/logs.rs"]
mod logs;
#[path = "ask_talk/permissions.rs"]
mod permissions;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::talks::{Fixture, ago, fixture, place_of, turn};
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_domain::zone::Zone;
use owo_git_engine::EngineError;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, ReadDecision, ReadView, SharingLevel, Span, Workspace};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

type Call = JoinHandle<Result<String, EngineError>>;
const WAIT: Duration = Duration::from_secs(15);
const PAUSE: Duration = Duration::from_millis(10);

fn open(home: &Path) -> Arc<Workspace> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let ws = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(
        ws.with_agents(&dir.join("claude"), &dir.join("codex"))
            .with_speaker(&home.join("missing")),
    )
}

async fn setup() -> Fixture {
    logs::listen();
    let mut it = fixture().await;
    it.workspace = open(it.home.path());
    let mut repo = it.workspace.repo(&it.id).unwrap();
    repo.ai_policy = AiPolicy::Allow;
    it.workspace.update(repo).unwrap();
    it.claude("one", "Title", &turn(20, "Original"));
    it.claude("two", "Second", &turn(25, "Second original"));
    let event =
        |kind: &str, payload: Value| json!({"timestamp":ago(20),"type":kind,"payload":payload});
    it.write(Path::new("codex/sessions/one.jsonl"),&[
        event("session_meta",json!({"id":"one","cwd":it.repo.path})),
        event("response_item",json!({"type":"message","role":"user","content":[{"type":"input_text","text":"Original"}]})),
        event("event_msg",json!({"type":"token_count","info":{"total_token_usage":{"input_tokens":11,"output_tokens":5},"last_token_usage":{"input_tokens":11,"output_tokens":5}}})),
    ]);
    it
}

impl Fixture {
    fn history(&self) -> Value {
        json!(self.workspace.asks(&self.id).unwrap())
    }

    fn history_file(&self) -> PathBuf {
        self.home
            .path()
            .join("asks")
            .join(format!("{}.json", self.id))
    }

    fn call(&self, folder: &Path, tool: &'static str, mut args: Value) -> Call {
        let caller = Caller::Outside(Visitor::new("bridge", "antigravity-client", ""));
        let ws = self.workspace.clone();
        args["folder"] = json!(folder);
        tokio::spawn(async move { ws.use_tool(&caller, tool, &args).await })
    }

    fn ask(&self, agent: &str, question: &str) -> Call {
        self.call(
            &self.repo.path,
            "ask_talk",
            json!({"agent":agent,"id":"one","question":question}),
        )
    }

    async fn pending(&self) -> ReadView {
        timeout(WAIT, async {
            loop {
                if let Some(view) = self.workspace.requests(None).await.reads.pop() {
                    return view;
                }
                sleep(PAUSE).await;
            }
        })
        .await
        .unwrap()
    }

    fn set(&self, level: SharingLevel) {
        self.workspace
            .set_sharing(Some(&self.id), Some(level))
            .unwrap();
    }

    async fn subscribed(&self) {
        self.workspace.plans(true).await.unwrap();
        self.set(SharingLevel::Ask);
    }

    async fn talk_count(&self) -> u64 {
        timeout(WAIT, async {
            loop {
                let view = self
                    .workspace
                    .talk_usage(Span::Days(3), Zone::fixed(0))
                    .await
                    .unwrap();
                if view.reading.is_none() {
                    return view.total.requests;
                }
                sleep(PAUSE).await;
            }
        })
        .await
        .unwrap()
    }
}

async fn finish(call: Call) -> Result<String, EngineError> {
    timeout(WAIT, call).await.unwrap().unwrap()
}

async fn refused(call: Call, code: &str) -> EngineError {
    let error = finish(call).await.unwrap_err();
    assert_eq!(error.code, code);
    error
}

async fn ready(folder: &Path) {
    timeout(WAIT, async {
        while !fs::read_to_string(folder.join("ask-pid")).is_ok_and(|s| !s.is_empty()) {
            sleep(PAUSE).await;
        }
    })
    .await
    .unwrap();
}

async fn gone(folder: &Path) {
    for name in ["ask-pid", "ask-child-pid"] {
        let pid = fs::read_to_string(folder.join(name)).unwrap();
        timeout(WAIT, async {
            loop {
                let status = std::process::Command::new("ps")
                    .args(["-p", &pid, "-o", "stat="])
                    .output()
                    .unwrap();
                let text = String::from_utf8_lossy(&status.stdout);
                if text.trim().is_empty() || text.trim().starts_with('Z') {
                    break;
                }
                sleep(PAUSE).await;
            }
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn copies_are_ephemeral_private_and_counted_only_once() {
    for agent in ["claude", "codex"] {
        let it = setup().await;
        it.subscribed().await;
        let home = it.home.path();
        let file = if agent == "claude" {
            it.place().join("one.jsonl")
        } else {
            PathBuf::from("codex/sessions/one.jsonl")
        };
        let file = home.join("agents").join(file);
        let before = fs::read(&file).unwrap();
        let count = it.talk_count().await;
        let secret = format!("ghp_{}", "q7Rt2mZx9KpL".repeat(3));
        let answer_secret = format!("ghp_{}", "w4VbN8sYc3Hd".repeat(3));
        let logs = logs::Logs::default();
        let guard = tracing::subscriber::set_default(logs.clone());
        let answer = finish(it.ask(agent, &format!("private-question {secret}")))
            .await
            .unwrap();
        drop(guard);
        let logs = logs.text();
        assert!(logs.contains("conversation access"));
        for private in [
            "private-question",
            "Answer ",
            "Title",
            "self-reported name",
            "--resume",
        ] {
            assert!(!logs.contains(private));
        }
        assert_eq!(before, fs::read(file).unwrap());
        assert_eq!(count, it.talk_count().await);
        assert!(answer.starts_with("Quoted records"));
        assert!(answer.contains("Answer •••⟨U+202E⟩"));
        assert!(answer.len() <= 16_000 && answer.ends_with("[Answer truncated]"));
        let input = it.repo.read("ask-input");
        let args = it.repo.read("ask-args");
        assert!(input.contains("Antigravity") && input.contains("private-question •••"));
        assert!(!args.contains("private-question"));
        let visits = json!(it.workspace.visits()).to_string();
        assert!(!visits.contains("private-question") && !visits.contains("Answer"));
        let disk = fs::read_to_string(it.history_file()).unwrap();
        for text in [&disk, &visits, &input, &args, &answer, &logs] {
            assert!(!text.contains(&secret) && !text.contains(&answer_secret));
        }
        let mode = fs::metadata(it.history_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0);
        let history = it.history();
        let one = &history["asks"][0];
        assert_eq!(one["answer"], answer);
        assert_eq!(one["asker"]["agent"], "antigravity");
        assert_eq!(one["payer"], "subscription");
        assert_eq!(one["state"], "done");
        assert!(one["ended_at"].is_string());
        assert_eq!(history["left_this_hour"], 9);
        let used = it.workspace.usage(3, &Zone::fixed(0), true).unwrap().total;
        assert_eq!(used.requests, 1);
        assert_eq!(
            used.input + used.output,
            if agent == "claude" { 9540 } else { 12 }
        );
        assert_eq!(one["tokens"]["output"], used.output);
    }
}

#[tokio::test]
async fn revoke_stop_pause_disconnect_and_tool_calls_kill_the_whole_group() {
    for (agent, mode) in [
        ("claude", "connection"),
        ("codex", "disconnect"),
        ("claude", "stop"),
        ("codex", "revoke"),
        ("claude", "pause"),
        ("claude", "use-tool"),
        ("codex", "use-tool"),
        ("claude", "get-permission"),
        ("codex", "get-permission"),
    ] {
        let it = setup().await;
        it.subscribed().await;
        let text = if matches!(mode, "use-tool" | "get-permission") {
            mode
        } else {
            "wait-copy"
        };
        let call = it.ask(agent, text);
        ready(&it.repo.path).await;
        let ws = &it.workspace;
        match mode {
            "disconnect" => {
                call.abort();
                assert!(call.await.unwrap_err().is_cancelled());
            }
            "connection" => {
                ws.end_sharing("bridge");
                refused(call, "cancelled").await;
            }
            "stop" => {
                let history = it.history();
                let id = history["asks"][0]["id"].as_str().unwrap();
                ws.clear_asks(&it.id).unwrap();
                ws.stop_ask(id).unwrap();
                refused(call, "ask_stopped").await;
            }
            "revoke" => {
                it.set(SharingLevel::Each);
                it.set(SharingLevel::Ask);
                refused(call, "ask_denied").await;
            }
            "pause" => {
                ws.change_visits(owo_git_engine::workspace::VisitsChange {
                    paused: Some(true),
                    ..Default::default()
                })
                .unwrap();
                refused(call, "agents_paused").await;
            }
            _ => {
                refused(call, "ask_used_tool").await;
            }
        }
        gone(&it.repo.path).await;
        let history = it.history();
        assert_eq!(history["asks"][0]["answer"], Value::Null);
        assert_eq!(
            history["asks"][0]["state"],
            if text == "wait-copy" {
                "stopped"
            } else {
                "failed"
            }
        );
    }
}

#[tokio::test]
async fn one_per_conversation_two_in_all_and_ten_per_rolling_hour_even_after_clear_and_restart() {
    let mut it = setup().await;
    it.subscribed().await;
    let a = it.ask("claude", "wait-copy");
    ready(&it.repo.path).await;
    refused(it.ask("claude", "duplicate"), "ask_busy").await;
    fs::remove_file(it.repo.path.join("ask-pid")).unwrap();
    let b = it.ask("codex", "wait-copy");
    ready(&it.repo.path).await;
    let third = it.call(
        &it.repo.path,
        "ask_talk",
        json!({"agent":"claude","id":"two","question":"third"}),
    );
    refused(third, "ask_busy").await;
    it.workspace.end_sharing("bridge");
    refused(a, "cancelled").await;
    refused(b, "cancelled").await;
    for _ in 0..8 {
        finish(it.ask("codex", "again")).await.unwrap();
    }
    assert_eq!(it.history()["left_this_hour"], 0);
    it.workspace.clear_asks(&it.id).unwrap();
    it.workspace = open(it.home.path());
    assert_eq!(it.history(), json!({"asks":[],"left_this_hour":0}));
    it.subscribed().await;
    let error = refused(it.ask("claude", "again"), "ask_too_many").await;
    assert!(error.detail.ends_with('Z'));
}
