//! The first `git` of an agent tells the service that this program stands in
//! for the real one. If that comes too late, the user is asked twice: about the
//! command, and then once more with the preview.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn unproven_service_gets_neither_key_nor_command() {
    /// Seen on a computer that ran several browsers at the same time.
    const BUSY: Duration = Duration::from_millis(900);
    let folder = tempfile::tempdir().unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(folder.path())
            .status()
            .unwrap()
            .success()
    );
    std::fs::write(folder.path().join("private.txt"), "test").unwrap();
    std::fs::create_dir(folder.path().join("bin")).unwrap();
    let git = folder.path().join("bin/git");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_owo-git-agent"), &git).unwrap();

    let service = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = service.local_addr().unwrap();
    let home = owo_git_engine::store::Home::isolated_in(folder.path());
    let gate = owo_git_engine::hold::Gate::open(&home, address.port()).unwrap();
    let impostor = TcpListener::bind("127.0.0.1:0").unwrap();
    impostor.set_nonblocking(true).unwrap();
    let answered = std::thread::spawn(move || {
        let (mut agent, _) = service.accept().unwrap();
        let mut request = [0; 1024];
        let length = agent.read(&mut request).unwrap();
        std::thread::sleep(BUSY);
        let body = r#"{"verdict":"go","proof":"wrong"}"#;
        let _ = write!(
            agent,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        String::from_utf8_lossy(&request[..length]).into_owned()
    });

    let begin = Instant::now();
    let status = Command::new(&git)
        .args(["add", "private.txt"])
        .current_dir(folder.path())
        .env(
            "OWO_GIT_AGENT_TASK_URL",
            format!("http://{}/api/v1/mcp", impostor.local_addr().unwrap()),
        )
        .env(
            "OWO_GIT_AGENT_TASK_TOKEN",
            format!("{}-{}", "wrong", "token"),
        )
        .output()
        .unwrap();
    assert!(!status.status.success());
    assert!(!folder.path().join(".git/index").exists());
    assert!(begin.elapsed() >= BUSY, "it did not wait for the answer");
    let request = answered.join().unwrap();
    assert!(request.starts_with("GET /api/v1/agents/holds"));
    assert!(!request.contains(&gate.key) && !request.contains("private.txt"));
    assert!(impostor.accept().is_err());
}

#[test]
fn an_offline_guard_still_allows_reads_but_explains_a_refused_write() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let git = bin.join("git");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_owo-git-agent"), &git).unwrap();
    let home = owo_git_engine::store::Home::isolated_in(dir.path());
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    owo_git_engine::hold::Gate::open(&home, port).unwrap();
    assert!(
        Command::new("git")
            .arg("init")
            .current_dir(dir.path())
            .output()
            .unwrap()
            .status
            .success()
    );
    for name in ["status", "diff", "add"] {
        let out = Command::new(&git)
            .arg(name)
            .arg(".")
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_eq!(out.status.success(), name != "add");
        if name == "add" {
            assert!(String::from_utf8_lossy(&out.stderr).contains("not running"));
        }
    }
    // These normally skip a duplicate approval, not the identity check.
    for marker in ["OWO_GIT_AGENT_INSIDE", "GIT_INDEX_FILE"] {
        let out = Command::new(&git)
            .args(["add", "."])
            .env(marker, "index")
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("not running"));
    }
}
