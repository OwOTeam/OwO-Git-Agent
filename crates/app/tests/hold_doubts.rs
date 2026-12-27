//! The hook that holds commands of Git, when something is not as it should be:
//! places that only a shell knows, messages and files that cannot be read, a Git
//! that does not answer, and nobody there to ask.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod service;

use std::io::Write;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use owo_git_engine::hold::Gate;
use owo_git_engine::store::{Home, write_json};
use reqwest::Method;
use serde_json::{Value, json};
use service::{Service, caller, hear, is_silent, programs, wait_for};

fn message(folder: &Path, line: &str) -> String {
    let message = json!({
        "hook_event_name": "PreToolUse", "session_id": "a", "cwd": folder, "tool_name": "Bash",
        "tool_input": { "command": line },
    });
    message.to_string()
}

struct Place {
    folder: tempfile::TempDir,
}

impl Place {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        for name in ["data", "user", "nowhere"] {
            std::fs::create_dir(folder.path().join(name)).unwrap();
        }
        Place { folder }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// The program with its own folder, which it takes for that of the user.
    fn service(&self) -> Service {
        Service::start_with(&self.at("data"), &[("HOME", &self.at("user"))])
    }

    /// A project below the folder of the user in which they want to be asked.
    async fn held(&self, service: &Service, name: &str) -> String {
        let folder = self.at("user").join(name);
        std::fs::create_dir(&folder).unwrap();
        let id = service.add_project(&folder).await;
        std::fs::write(folder.join("a.txt"), "x\n").unwrap();
        let (path, on) = (format!("/projects/{id}/hold"), json!({ "on": true }));
        let done = service.ask(&service.token, Method::PUT, &path, &on).await;
        assert_eq!(done.0, 204);
        id
    }

    fn hook(&self, folder: &Path, message: &str, settings: &[(&str, &Path)]) -> Output {
        let mut child = Command::new(programs()[0])
            .args(["agent-hold", "claude"])
            .current_dir(folder)
            .env("OWO_GIT_AGENT_HOME", self.at("data"))
            .env("HOME", self.at("user"))
            .envs(settings.iter().copied())
            .env_remove("OWO_GIT_AGENT_TASK_URL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(message.as_bytes()).unwrap();
        drop(input);
        wait_for("the hook still waits", || child.try_wait().unwrap());
        child.wait_with_output().unwrap()
    }

    fn runs(&self, folder: &Path, line: &str) -> Output {
        self.hook(folder, &message(folder, line), &[])
    }

    /// Everything that was written down since the last time: where, and what.
    fn missed(&self) -> Vec<(Option<String>, Value)> {
        let file = self.at("data").join("missed-commands.jsonl");
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::remove_file(file);
        let lines = text.lines().map(|line| {
            let missed: Value = serde_json::from_str(line).unwrap();
            let project = missed["project"].as_str().map(str::to_owned);
            (project, missed["operations"].clone())
        });
        lines.collect()
    }
}

/// Says no to the next question, and returns it.
async fn refuse(service: &Service) -> Value {
    for _ in 0..400 {
        let (_, all) = service.read(&service.token, "/agents/requests").await;
        if let Some(request) = all["requests"].get(0) {
            let path = format!("/agents/requests/{}", request["id"].as_str().unwrap());
            let no = json!({ "decision": "no", "round": request["round"], "reason": "" });
            let done = service.ask(&service.token, Method::POST, &path, &no).await;
            assert_eq!(done.0, 204);
            return request.clone();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no question");
}

fn is_denied(output: &Output) -> bool {
    String::from_utf8_lossy(&output.stdout).contains(r#""permissionDecision":"deny""#)
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_is_there_is_asked_and_nobody_is_written_down() {
    let place = std::sync::Arc::new(Place::new());
    let service = place.service();
    let shop = place.held(&service, "shop").await;
    let cafe = place.held(&service, "cafe").await;
    let (inside, outside) = (place.at("user").join("shop"), place.at("nowhere"));
    let asked = async |folder: &Path, text: String| {
        let (place, folder) = (std::sync::Arc::clone(&place), folder.to_owned());
        let hook = tokio::task::spawn_blocking(move || place.hook(&folder, &text, &[]));
        let request = refuse(&service).await;
        assert!(is_denied(&hook.await.unwrap()));
        request
    };
    // Written the way people do it, from somewhere else.
    for line in [
        "git -C ~/shop push",
        "cd ~/shop && git push",
        "cd && cd shop && git push",
        "git -C \"$HOME/shop\" push",
        "pushd ~/shop; git push",
    ] {
        let request = asked(&outside, message(&outside, line)).await;
        assert_eq!(request["project"], json!(shop), "{line}");
        assert_eq!(request["lost"], json!(false), "{line}");
    }
    let request = asked(&inside, message(&inside, "git -C \"$X\" push")).await;
    assert_eq!(request["lost"], json!(true));
    let broken = "{\"tool_input\": {\"command\": \"git push".to_owned();
    let request = asked(&inside, broken.clone()).await;
    assert_eq!(request["command"], json!(broken));
    // Only the service still knows who wants to be asked.
    let consents = place.at("data").join("held.json");
    let good = std::fs::read(&consents).unwrap();
    std::fs::write(&consents, "{").unwrap();
    asked(&inside, message(&inside, "git push")).await;
    std::fs::write(&consents, &good).unwrap();
    assert!(is_silent(&place.runs(&outside, "git push")));
    assert!(place.missed().is_empty());

    // Now nobody is there.
    service.quit().await;
    let (push, both) = (json!(["push"]), json!(["commit", "push"]));
    let line = "git -C ~/shop commit -m x; git -C ~/shop push; cd ~/cafe; git push";
    assert!(is_silent(&place.runs(&outside, line)));
    let expected = [(Some(shop.clone()), both), (Some(cafe), push.clone())];
    assert_eq!(place.missed(), expected);
    let mine = [(Some(shop.clone()), push.clone())];
    assert!(is_silent(&place.runs(&inside, "git -C \"$X\" push")));
    assert_eq!(place.missed(), mine);
    assert!(is_silent(&place.runs(&outside, "git -C \"$X\" push")));
    assert_eq!(place.missed(), [(None, push.clone())]);
    assert!(is_silent(&place.hook(&inside, &broken, &[])));
    assert_eq!(place.missed(), [(Some(shop.clone()), json!(["other"]))]);
    // Without a Git that could be started, too.
    let empty = place.at("nowhere");
    let text = message(&inside, "git push");
    assert!(is_silent(&place.hook(&inside, &text, &[("PATH", &empty)])));
    assert_eq!(place.missed(), mine);
    std::fs::write(&consents, "{").unwrap();
    assert!(is_silent(&place.runs(&inside, "git push")));
    assert_eq!(place.missed(), mine);
    std::fs::write(&consents, &good).unwrap();
    let list = place.at("data").join("projects.json");
    std::fs::write(&list, "{").unwrap();
    assert!(is_silent(&place.runs(&inside, "git push")));
    assert_eq!(place.missed(), [(None, push)]);
}

#[test]
fn a_git_that_never_answers_does_not_outlast_the_hook() {
    let place = Place::new();
    let held = json!({ "projects": ["p"], "hooks": [] });
    write_json(&place.at("data").join("held.json"), &held).unwrap();
    let programs = place.at("programs");
    std::fs::create_dir(&programs).unwrap();
    let git = programs.join("git");
    std::fs::write(&git, "#!/bin/sh\nexec /bin/sleep 60\n").unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
    let folder = place.at("nowhere");
    // Many names, and still one end for all of them.
    let line = "git -C \"$X\" one; git two; git three; git four; git five; git six";
    let start = Instant::now();
    let output = place.hook(&folder, &message(&folder, line), &[("PATH", &programs)]);
    assert!(is_silent(&output));
    assert!(
        start.elapsed() < Duration::from_secs(12),
        "{:?}",
        start.elapsed()
    );
    // Nobody knows what they stand for, so they count.
    assert_eq!(place.missed(), [(None, json!(["other"]))]);
}

/// After a crash, somebody else can listen where the service was.
#[test]
fn a_stranger_hears_nothing_and_decides_nothing() {
    let place = Place::new();
    let held = json!({ "projects": ["p"], "hooks": [] });
    write_json(&place.at("data").join("held.json"), &held).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let gate = Gate::open(&Home::isolated_in(&place.at("data")), port).unwrap();
    let stranger = std::thread::spawn(move || {
        let mut connection = caller(&listener);
        let heard = hear(&mut connection, "\r\n\r\n");
        let go = r#"{"verdict":"go","proof":"x"}"#;
        let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: 28\r\n\r\n{go}");
        connection.write_all(answer.as_bytes()).unwrap();
        // It would hear the line now.
        let mut rest = String::new();
        let _ = std::io::Read::read_to_string(&mut connection, &mut rest);
        heard + &rest
    });
    let folder = place.at("nowhere");
    let output = place.runs(&folder, "git -C \"$SECRET_NAME\" push");
    assert!(is_silent(&output));
    let heard = stranger.join().unwrap();
    assert!(!heard.contains("SECRET_NAME") && !heard.contains(&gate.answer));
    // It was nobody who could ask, so the user hears of it later.
    assert_eq!(place.missed(), [(None, json!(["push"]))]);
}
