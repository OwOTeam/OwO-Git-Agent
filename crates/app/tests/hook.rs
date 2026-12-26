//! The program as the hook of an agent (ADR-0060): what leaves it, that nobody
//! notices it, and that the service takes a step only with the right key.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use owo_git_engine::follow::Ear;
use owo_git_engine::store::Home;
use serde_json::{Value, json};

const SECRET: &str = "hunter2";
/// The hook itself gives up after 0.2 seconds. The rest is for a busy computer.
const SOON: Duration = Duration::from_secs(5);

/// Runs the program as an agent does it.
fn hooked(program: &str, home: &Path, message: &str) -> Output {
    let mut child = Command::new(program)
        .args(["agent-step", "claude"])
        .env("OWO_GIT_AGENT_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // It would fail here if the program did not read all of it.
    child
        .stdin
        .take()
        .unwrap()
        .write_all(message.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn programs() -> [&'static str; 2] {
    // The second one is for Windows, and does the same without the first one.
    [
        env!("CARGO_BIN_EXE_owo-git-agent"),
        env!("CARGO_BIN_EXE_owo-git-agent-start"),
    ]
}

fn message(folder: &Path) -> String {
    let input = json!({ "command": format!("TOKEN={SECRET} cargo test"), "description": SECRET });
    let message = json!({
        "hook_event_name": "PreToolUse", "session_id": "a", "cwd": folder, "prompt": SECRET,
        "tool_name": "Bash", "tool_use_id": "1", "tool_input": input,
    });
    message.to_string()
}

fn is_silent(output: &Output) -> bool {
    output.status.success() && output.stdout.is_empty() && output.stderr.is_empty()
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

struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if let Some(found) = look() {
            return found;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{what}");
}

#[tokio::test]
async fn the_service_takes_a_step_only_with_its_key() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let port = {
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        free.local_addr().unwrap().port()
    };
    let mut service = Service(
        Command::new(programs()[0])
            .args(["serve", "--port", &port.to_string()])
            .env("OWO_GIT_AGENT_HOME", folder.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let token = wait_for("the token", || {
        std::fs::read_to_string(folder.path().join("token")).ok()
    });
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let url = |path: &str| format!("http://127.0.0.1:{port}/api/v1{path}");
    let connects = || std::net::TcpStream::connect(("127.0.0.1", port)).ok();
    wait_for("the service", connects);
    assert!(Ear::find(&home).is_none());

    // The user follows a project, and only then somebody listens.
    let project = tempfile::tempdir().unwrap();
    let made = Command::new("git")
        .args(["init", "-q"])
        .current_dir(project.path())
        .status();
    assert!(made.unwrap().success());
    let paths = json!({ "paths": [project.path()] });
    let added = client
        .post(url("/projects"))
        .bearer_auth(&token)
        .json(&paths);
    let added: Value = added.send().await.unwrap().json().await.unwrap();
    let id = added[0]["repo"]["id"].as_str().unwrap();
    let follow = client.put(url(&format!("/projects/{id}/follow")));
    let follow = follow.bearer_auth(&token).json(&json!({ "on": true }));
    assert_eq!(follow.send().await.unwrap().status().as_u16(), 204);
    let ear = Ear::find(&home).unwrap();
    assert_eq!(ear.port, port);
    let who = json!({ "agent": "claude", "talk": "a", "helper": null });
    let step = json!({ "who": who, "at": 0, "folder": "/p", "what": { "kind": "asked" } });
    let say = async |key: &str| {
        let request = client.post(url("/agents/steps")).bearer_auth(key);
        let answer = request.json(&step).send().await;
        answer.unwrap().status().as_u16()
    };
    assert_eq!(say(&ear.key).await, 204);
    assert_eq!((say("").await, say(&token).await), (401, 401));
    // And the key opens nothing else.
    let other = client.get(url("/projects")).bearer_auth(&ear.key).send();
    assert_eq!(other.await.unwrap().status().as_u16(), 401);

    let quit = client.post(url("/quit")).bearer_auth(&token).send();
    assert_eq!(quit.await.unwrap().status().as_u16(), 204);
    wait_for("the end", || service.0.try_wait().unwrap());
    assert!(Ear::find(&home).is_none());
    let logs = std::fs::read_dir(folder.path().join("logs")).unwrap();
    let logs: String = logs
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .collect();
    assert!(!logs.contains(&ear.key) && !logs.contains("/agents/steps\",\"status\":204"));
}
