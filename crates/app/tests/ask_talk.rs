//! FR-203. Only the signed-in page manages copies. A copy itself cannot
//! start a nested bridge or become visible through the hooks.
#![allow(clippy::unwrap_used)]

mod service;

use std::io::{ErrorKind, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};

use owo_git_engine::agents::ASK_COPY;
use owo_git_engine::follow::Ear;
use owo_git_engine::hold::Gate;
use owo_git_engine::store::{Home, write_json};
use reqwest::Method;
use serde_json::{Value, json};
use service::{Service, is_silent, programs};

#[test]
fn the_copy_cannot_start_a_bridge_or_report_steps() {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(dir.path());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    Ear::open(&home, port).unwrap();
    Gate::open(&home, port).unwrap();
    let held = json!({ "projects": ["p"], "hooks": [] });
    write_json(&dir.path().join("held.json"), &held).unwrap();
    let message = json!({
        "hook_event_name": "PreToolUse", "session_id": "a", "cwd": dir.path(),
        "tool_name": "Bash", "tool_use_id": "1", "tool_input": { "command": "git add -A" }
    });
    for program in programs() {
        let mut child = Command::new(program);
        child
            .env(ASK_COPY, "1")
            .env("OWO_GIT_AGENT_HOME", dir.path())
            .env_remove("OWO_GIT_AGENT_TASK_URL")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let bridge = child.arg("mcp").output().unwrap();
        assert!(!bridge.status.success());
        assert!(bridge.stdout.is_empty());
        assert!(String::from_utf8_lossy(&bridge.stderr).contains("ask_nested"));
        for verb in ["agent-step", "agent-hold"] {
            let mut hook = Command::new(program)
                .env(ASK_COPY, "1")
                .env("OWO_GIT_AGENT_HOME", dir.path())
                .env_remove("OWO_GIT_AGENT_TASK_URL")
                .args([verb, "claude"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            writeln!(hook.stdin.take().unwrap(), "{message}").unwrap();
            assert!(is_silent(&hook.wait_with_output().unwrap()));
        }
    }
    assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
}

#[tokio::test]
async fn only_the_page_can_manage_sharing_and_read_answers() {
    let dir = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let absent = dir.path().join("absent");
    let service = Service::start_with(
        dir.path(),
        &[
            ("CLAUDE_CONFIG_DIR", dir.path()),
            ("CODEX_HOME", dir.path()),
            ("OWO_GIT_AGENT_CLAUDE", &absent),
            ("OWO_GIT_AGENT_CODEX", &absent),
            ("OWO_GIT_AGENT_ANTIGRAVITY", &absent),
        ],
    );
    let token = &service.token;
    let id = service.add_project(project.path()).await;
    let history = format!("/agents/asks?project={id}");
    let stop = "/agents/asks/gone/stop";
    let sharing = "/agents/sharing";
    for (method, path) in [
        (Method::GET, sharing),
        (Method::POST, sharing),
        (Method::GET, &history),
        (Method::DELETE, &history),
        (Method::POST, stop),
    ] {
        assert_eq!(service.ask("", method, path, &Value::Null).await.0, 401);
    }
    let empty = json!({ "all": "first", "projects": {}, "active": [] });
    assert_eq!(service.read(token, sharing).await, (200, empty.clone()));
    let change = async |body: Value| service.ask(token, Method::POST, sharing, &body).await;
    for invalid in [
        json!({"allow":true}),
        json!({"project":id}),
        json!({"level":null}),
        json!({"level":"read"}),
        json!({"project":null,"level":"ask"}),
    ] {
        assert_eq!(change(invalid).await.0, 400);
    }
    let own = json!({ "all":"first", "projects":{ (id.clone()):"each" }, "active":[] });
    assert_eq!(
        change(json!({"project":id,"level":"each"})).await,
        (200, own)
    );
    assert_eq!(
        change(json!({"project":id,"level":null})).await,
        (200, empty)
    );
    let asks = json!({"asks":[],"left_this_hour":10});
    for method in [Method::GET, Method::DELETE] {
        let invalid = service
            .ask(token, method, "/agents/asks", &Value::Null)
            .await;
        assert_eq!(invalid.1["code"], "20001_bad_request");
    }
    assert_eq!(service.read(token, &history).await, (200, asks));
    assert_eq!(
        service
            .ask(token, Method::DELETE, &history, &Value::Null)
            .await
            .0,
        204
    );
    let stopped = service.ask(token, Method::POST, stop, &Value::Null).await;
    assert_eq!(stopped.1["code"], "20880_request_over");
    service.quit().await;
}

#[test]
fn closing_the_bridge_also_drops_a_question_from_inside_a_task() {
    // The local service accepts both connections but answers neither.
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let folder = dir.path().join("turn-test");
    let bin = folder.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    write_json(
        &folder.join("bridge.json"),
        &(address.port(), concat!("te", "st")),
    )
    .unwrap();
    let paths = std::env::var_os("PATH").unwrap();
    let paths = std::iter::once(bin).chain(std::env::split_paths(&paths));
    let mut child = Command::new(programs()[0])
        .arg("mcp")
        .current_dir(dir.path())
        .env("PATH", std::env::join_paths(paths).unwrap())
        .env("OWO_GIT_AGENT_HOME", dir.path())
        .env("OWO_GIT_AGENT_TASK_TURN", "1")
        .env_remove("OWO_GIT_AGENT_TASK_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let call = json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"ask_talk","arguments":{"agent":"codex","id":"example","question":"Why?"}}
    });
    let mut pipe = child.stdin.take().unwrap();
    writeln!(pipe, "{call}").unwrap();
    let _first = service::caller(&listener);
    let _second = service::caller(&listener);
    drop(pipe);
    service::wait_for("the bridge did not cancel its requests", || {
        child.try_wait().unwrap()
    });
    assert!(is_silent(&child.wait_with_output().unwrap()));
}

#[test]
fn a_task_without_its_bridge_credentials_never_gets_outside_tools() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(programs()[0])
        .arg("mcp")
        .env("OWO_GIT_AGENT_HOME", dir.path())
        .env("OWO_GIT_AGENT_TASK_TURN", "1")
        .env_remove("OWO_GIT_AGENT_TASK_TOKEN")
        .env_remove("OWO_GIT_AGENT_TASK_URL")
        .env("PATH", dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    assert!(!child.wait().unwrap().success());
}
