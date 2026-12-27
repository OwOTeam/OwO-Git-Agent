//! The program as the hook that holds commands of Git (ADR-0072): it stops a
//! line only after a "no", and stands in the way of nothing else.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod service;

use std::io::Write;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Output};
use std::time::Duration;

use owo_git_engine::hold::Gate;
use owo_git_engine::store::{Home, write_json};
use reqwest::Method;
use serde_json::{Value, json};
use service::{Service, caller, hear, hook, is_silent, programs, wait_for};

const COMMIT: &str = "git add -A && git commit -m 'fix: x'";

fn message(folder: &Path, line: &str) -> String {
    let message = json!({
        "hook_event_name": "PreToolUse", "session_id": "a", "cwd": folder, "tool_name": "Bash",
        "tool_use_id": "1", "tool_input": { "command": line, "description": "x" },
    });
    message.to_string()
}

fn hooked(program: &str, home: &Path, agent: &str, message: &str) -> Output {
    ended(hook(program, home, ["agent-hold", agent], message))
}

/// The hook itself would wait for the user for more than ten minutes.
fn ended(mut child: Child) -> Output {
    wait_for("the hook still waits", || child.try_wait().unwrap());
    child.wait_with_output().unwrap()
}

/// What the agent is told: the decision, and why.
fn told(output: &Output) -> (String, String) {
    assert!(output.status.success() && output.stderr.is_empty());
    let said: Value = serde_json::from_slice(&output.stdout).unwrap();
    let said = &said["hookSpecificOutput"];
    assert_eq!(said["hookEventName"], "PreToolUse");
    let word = |name: &str| said[name].as_str().unwrap_or_default().to_owned();
    (word("permissionDecision"), word("permissionDecisionReason"))
}

/// The user wants to be asked in one project. Which one does not matter here.
fn held_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let held = json!({ "projects": ["p"], "hooks": [] });
    // As the program writes it. What the hook cannot read is as if nobody wanted to be asked.
    write_json(&home.path().join("held.json"), &held).unwrap();
    home
}

/// Without this, a test in which nobody is asked could be right for another reason.
fn assert_that_a_commit_is_asked_about(home: &Path, listener: &TcpListener) {
    let text = message(Path::new("/p"), COMMIT);
    let waiting = hook(programs()[0], home, ["agent-hold", "claude"], &text);
    // It is gone at once, so the line runs.
    drop(caller(listener));
    assert!(is_silent(&ended(waiting)));
}

#[test]
fn most_lines_are_not_even_sent() {
    let home = held_home();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    Gate::open(&Home::isolated_in(home.path()), port).unwrap();
    let folder = Path::new("/p");
    let long = format!("echo '{}'", "git ".repeat(500_000));
    let other = message(folder, COMMIT).replace("PreToolUse", "PostToolUse");
    let tool = message(folder, COMMIT).replace("\"Bash\"", "\"Write\"");
    for text in [
        message(folder, "npm test"),
        message(folder, "git status && git diff --stat | head"),
        message(folder, "grep -rn 'git push' docs"),
        message(folder, &long),
        other,
        tool,
    ] {
        for program in programs() {
            assert!(is_silent(&hooked(program, home.path(), "claude", &text)));
        }
    }
    assert!(listener.accept().is_err(), "somebody was asked");
    assert!(!home.path().join("missed-commands.jsonl").exists());
    assert_that_a_commit_is_asked_about(home.path(), &listener);

    // Nobody wants to be asked in any project.
    std::fs::remove_file(home.path().join("held.json")).unwrap();
    let text = message(folder, COMMIT);
    assert!(is_silent(&hooked(
        programs()[0],
        home.path(),
        "claude",
        &text
    )));
    assert!(listener.accept().is_err());
}

/// An answer after which the connection goes on.
fn ok(body: &str) -> String {
    let length = body.len();
    format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{body}")
}

/// Runs the hook against a service that shows who it is and answers with this,
/// and returns what the hook prints and what it has sent about the line.
fn answered(program: &str, agent: &str, line: &str, answer: &str) -> (Output, String) {
    let home = held_home();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let gate = Gate::open(&Home::isolated_in(home.path()), port).unwrap();
    let answer = answer.replace("PROOF", &gate.answer);
    let proof = ok(&json!({ "proof": gate.answer }).to_string());
    let service = std::thread::spawn(move || {
        let mut connection = caller(&listener);
        // Nothing about the line before that.
        let first = hear(&mut connection, "\r\n\r\n");
        assert!(first.starts_with("GET /api/v1/agents/holds ") && !first.contains("commit"));
        connection.write_all(proof.as_bytes()).unwrap();
        let heard = hear(&mut connection, "\"posix\"}");
        connection.write_all(answer.as_bytes()).unwrap();
        heard
    });
    let output = hooked(program, home.path(), agent, &message(Path::new("/p"), line));
    let Ok(heard) = service.join() else {
        panic!("{program}, {agent}, {line}: not asked, and said {output:?}");
    };
    assert!(heard.contains(&format!("Authorization: Bearer {}\r\n", gate.key)));
    // The other key is only for the way back.
    assert!(!heard.contains(&gate.answer));
    (output, heard)
}

#[test]
fn only_the_real_service_decides() {
    // Without a length, up to the end of the connection.
    let ok = |body: &str| format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}");
    let go = ok(r#"{"verdict":"go","proof":"PROOF"}"#);
    let no = ok(r#"{"verdict":"no","reason":"Not \"now\"","proof":"PROOF"}"#);
    for program in programs() {
        let (output, heard) = answered(program, "claude", COMMIT, &no);
        assert_eq!(told(&output), ("deny".to_owned(), "Not \"now\"".to_owned()));
        let (_, body) = heard.split_once("\r\n\r\n").unwrap();
        let body: Value = serde_json::from_str(body).unwrap();
        assert_eq!(
            (&body["line"], &body["folder"]),
            (&json!(COMMIT), &json!("/p"))
        );
        let (output, _) = answered(program, "codex", COMMIT, &no);
        assert_eq!(told(&output).0, "deny");
        let (output, _) = answered(program, "claude", COMMIT, &go);
        assert_eq!(told(&output), ("allow".to_owned(), String::new()));
    }
    let program = programs()[0];
    // Codex has no such word, and the user has not seen what else is in a line.
    assert!(is_silent(&answered(program, "codex", COMMIT, &go).0));
    let more = format!("{COMMIT} && npm publish");
    assert!(is_silent(&answered(program, "claude", &more, &go).0));
    for word in ["free", "partly"] {
        let answer = ok(&json!({ "verdict": word, "proof": "PROOF" }).to_string());
        let (output, _) = answered(program, "claude", COMMIT, &answer);
        assert!(is_silent(&output), "{word}");
    }
    // The service is there, but this is no yes. The agent may try again.
    for answer in [
        ok(r#"{"verdict":"go","proof":"x"}"#),
        ok(r#"{"verdict":"no","reason":"x","proof":""}"#),
        ok(r#"{"verdict":"go"}"#),
        ok("{"),
        "HTTP/1.1 500 Oh\r\n\r\n{\"verdict\":\"no\",\"reason\":\"x\",\"proof\":\"PROOF\"}"
            .to_owned(),
        String::new(),
    ] {
        let (output, _) = answered(program, "claude", COMMIT, &answer);
        let (decision, reason) = told(&output);
        assert_eq!(decision, "deny", "{answer}");
        assert!(reason.contains("Nothing was done"), "{reason}");
    }
}

#[test]
fn a_task_of_this_program_is_not_asked_twice() {
    let home = held_home();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    Gate::open(&Home::isolated_in(home.path()), port).unwrap();
    let mut child = std::process::Command::new(programs()[0])
        .args(["agent-hold", "claude"])
        .env("OWO_GIT_AGENT_HOME", home.path())
        .env("OWO_GIT_AGENT_TASK_URL", "http://127.0.0.1:1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let text = message(Path::new("/p"), COMMIT);
    let mut input = child.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    assert!(is_silent(&ended(child)));
    assert!(listener.accept().is_err());
    assert_that_a_commit_is_asked_about(home.path(), &listener);
}

/// The only question, as soon as it can be answered.
async fn question(service: &Service) -> Value {
    for _ in 0..600 {
        let all = service.read(&service.token, "/agents/requests");
        let (_, all) = all.await;
        if let Some(request) = all["requests"].get(0) {
            return request.clone();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no question");
}

#[tokio::test]
async fn waits_for_the_user_and_says_what_was_missed() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let service = Service::start(folder.path());
    let project = tempfile::tempdir().unwrap();
    let id = service.add_project(project.path()).await;
    let token = service.token.clone();
    assert!(Gate::find(&home).is_none());
    let (path, on) = (format!("/projects/{id}/hold"), json!({ "on": true }));
    let switched = service.ask(&token, Method::PUT, &path, &on).await;
    assert_eq!(switched.0, 204);
    let gate = Gate::find(&home).unwrap();
    assert_eq!(gate.port, service.port);
    std::fs::write(project.path().join("a.txt"), "x\n").unwrap();

    let run = || {
        let text = message(project.path(), COMMIT);
        hook(
            programs()[0],
            folder.path(),
            ["agent-hold", "claude"],
            &text,
        )
    };
    for (decision, expected) in [("no", "deny"), ("agree", "allow")] {
        let mut waiting = run();
        let request = question(&service).await;
        assert_eq!(
            (&request["command"], &request["held"]),
            (&json!(COMMIT), &json!(true))
        );
        assert!(waiting.try_wait().unwrap().is_none());
        let path = format!("/agents/requests/{}", request["id"].as_str().unwrap());
        let answer = json!({ "decision": decision, "round": request["round"], "reason": "" });
        let answered = service.ask(&token, Method::POST, &path, &answer).await;
        assert_eq!(answered.0, 204);
        assert_eq!(told(&ended(waiting)).0, expected);
    }
    // The agent was stopped, so nobody waits for an answer any more.
    let mut waiting = run();
    question(&service).await;
    waiting.kill().unwrap();
    waiting.wait().unwrap();
    let mut left = Value::Null;
    for _ in 0..600 {
        let all = service.read(&token, "/agents/requests");
        left = all.await.1["requests"].clone();
        if left == json!([]) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(left, json!([]), "nobody waits for this answer any more");

    // Neither key opens the door of the other.
    let line = json!({
        "who": { "agent": "claude", "talk": "a", "helper": null },
        "folder": project.path(), "line": "git status", "shell": "posix",
    });
    let asked = async |key: &str| {
        service
            .ask(key, Method::POST, "/agents/holds", &line)
            .await
            .0
    };
    assert_eq!((asked(&gate.key).await, asked(&token).await), (200, 401));
    let other = service.read(&gate.key, "/projects");
    assert_eq!(other.await.0, 401);

    // The program is closed while an agent waits, and stays closed.
    let waiting = run();
    question(&service).await;
    service.quit().await;
    assert!(Gate::find(&home).is_none());
    let (decision, reason) = told(&ended(waiting));
    assert!(
        decision == "deny" && reason.contains("is being closed"),
        "{reason}"
    );
    for _ in 0..2 {
        assert!(is_silent(&ended(run())));
    }
    // It is about no project that is held.
    let elsewhere = tempfile::tempdir().unwrap();
    let text = message(elsewhere.path(), COMMIT);
    assert!(is_silent(&hooked(
        programs()[0],
        folder.path(),
        "claude",
        &text
    )));

    let service = Service::start(folder.path());
    let get = async || {
        let missed = service.read(&service.token, "/agents/missed");
        missed.await.1
    };
    let missed = wait_for("the list", || {
        let text = std::fs::read_to_string(folder.path().join("missed-commands.jsonl"));
        text.ok().filter(|text| text.lines().count() == 2)
    });
    assert!(!missed.contains("fix: x"), "{missed}");
    let missed = get().await;
    assert_eq!(missed.as_array().unwrap().len(), 2);
    assert_eq!(missed[0]["operations"], json!(["stage", "commit"]));
    assert_eq!(
        (&missed[0]["project"], &missed[0]["agent"]),
        (&json!(id), &json!("claude"))
    );
    let seen = json!({ "until": missed[0]["seconds"] });
    let path = "/agents/missed/seen";
    let forgotten = service.ask(&service.token, Method::POST, path, &seen);
    assert_eq!(forgotten.await.0, 204);
    assert_eq!(get().await, json!([]));
    service.quit().await;

    let logs = std::fs::read_dir(folder.path().join("logs")).unwrap();
    let logs: String = logs
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .collect();
    for secret in [&gate.key[..], &gate.answer, "fix: x"] {
        assert!(!logs.contains(secret));
    }
}
