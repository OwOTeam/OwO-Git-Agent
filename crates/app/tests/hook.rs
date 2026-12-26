//! The program as the hook of an agent (ADR-0060): what leaves it, that nobody
//! notices it, and that the service takes a step only with the right key.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod service;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};

use owo_git_engine::follow::Ear;
use owo_git_engine::store::Home;
use reqwest::Method;
use serde_json::{Value, json};
use service::{Service, hook, is_silent, programs};

const SECRET: &str = "hunter2";
/// The hook itself gives up after 0.2 seconds. The rest is for a busy computer.
const SOON: Duration = Duration::from_secs(5);

fn hooked(program: &str, home: &Path, message: &str) -> Output {
    let child = hook(program, home, ["agent-step", "claude"], message);
    child.wait_with_output().unwrap()
}

fn message(folder: &Path) -> String {
    let input = json!({ "command": format!("TOKEN={SECRET} cargo test"), "description": SECRET });
    let message = json!({
        "hook_event_name": "PreToolUse", "session_id": "a", "cwd": folder, "prompt": SECRET,
        "tool_name": "Bash", "tool_use_id": "1", "tool_input": input,
    });
    message.to_string()
}

#[test]
fn only_the_kind_of_a_step_leaves_the_program() {
    for program in programs() {
        let home = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let key = Ear::open(&Home::isolated_in(home.path()), port)
            .unwrap()
            .key;
        let service = std::thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let mut heard = String::new();
            let mut part = [0; 4096];
            while !heard.ends_with("}}}") {
                let count = connection.read(&mut part).unwrap();
                heard.push_str(std::str::from_utf8(&part[..count]).unwrap());
            }
            connection
                .write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
                .unwrap();
            heard
        });
        assert!(is_silent(&hooked(
            program,
            home.path(),
            &message(Path::new("/p"))
        )));
        let heard = service.join().unwrap();
        assert!(!heard.contains(SECRET), "{heard}");
        assert!(heard.contains(&format!("Authorization: Bearer {key}\r\n")));
        let (_, body) = heard.split_once("\r\n\r\n").unwrap();
        let body: Value = serde_json::from_str(body).unwrap();
        let runs = json!({ "kind": "runs", "category": "test", "operation": null });
        assert_eq!(
            body["what"],
            json!({ "kind": "began", "id": "1", "deed": runs })
        );
    }
}

#[test]
fn nobody_notices_when_nobody_listens() {
    let home = tempfile::tempdir().unwrap();
    // More than fits into a pipe.
    let long = message(Path::new("/p")).replace(SECRET, &"x".repeat(1_000_000));
    for program in programs() {
        assert!(is_silent(&hooked(program, home.path(), &long)));
    }
    let program = programs()[0];
    // It listens, but never answers.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    Ear::open(&Home::isolated_in(home.path()), port).unwrap();
    let start = Instant::now();
    assert!(is_silent(&hooked(program, home.path(), &long)));
    assert!(start.elapsed() < SOON);
    // The service has gone without a word.
    drop(listener);
    assert!(is_silent(&hooked(program, home.path(), &long)));
    assert!(is_silent(&hooked(program, home.path(), "no message")));
}

#[tokio::test]
async fn the_service_takes_a_step_only_with_its_key() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let service = Service::start(folder.path());
    let token = service.token.clone();
    assert!(Ear::find(&home).is_none());

    // The user follows a project, and only then somebody listens.
    let project = tempfile::tempdir().unwrap();
    let id = service.add_project(project.path()).await;
    let (path, on) = (format!("/projects/{id}/follow"), json!({ "on": true }));
    let followed = service.ask(&token, Method::PUT, &path, &on).await;
    assert_eq!(followed.0, 204);
    let ear = Ear::find(&home).unwrap();
    assert_eq!(ear.port, service.port);
    let who = json!({ "agent": "claude", "talk": "a", "helper": null });
    let step = json!({ "who": who, "at": 0, "folder": "/p", "what": { "kind": "asked" } });
    let say = async |key: &str| {
        let answer = service.ask(key, Method::POST, "/agents/steps", &step);
        answer.await.0
    };
    assert_eq!(say(&ear.key).await, 204);
    assert_eq!((say("").await, say(&token).await), (401, 401));
    // And the key opens nothing else.
    let other = service.read(&ear.key, "/projects");
    assert_eq!(other.await.0, 401);

    service.quit().await;
    assert!(Ear::find(&home).is_none());
    let logs = std::fs::read_dir(folder.path().join("logs")).unwrap();
    let logs: String = logs
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .collect();
    assert!(!logs.contains(&ear.key) && !logs.contains("/agents/steps\",\"status\":204"));
}
