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
fn waits_for_a_service_that_is_busy() {
    /// Seen on a computer that ran several browsers at the same time.
    const BUSY: Duration = Duration::from_millis(900);
    let folder = tempfile::tempdir().unwrap();
    let git = folder.path().join("git");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_owo-git-agent"), &git).unwrap();

    let service = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = service.local_addr().unwrap();
    let answered = std::thread::spawn(move || {
        let (mut agent, _) = service.accept().unwrap();
        let mut request = [0; 1024];
        let length = agent.read(&mut request).unwrap();
        std::thread::sleep(BUSY);
        let _ = agent.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        String::from_utf8_lossy(&request[..length]).into_owned()
    });

    let begin = Instant::now();
    let status = Command::new(&git)
        .arg("--version")
        .env(
            "OWO_GIT_AGENT_TASK_URL",
            format!("http://{address}/api/v1/mcp"),
        )
        .env("OWO_GIT_AGENT_TASK_TOKEN", "token")
        .output()
        .unwrap();
    assert!(status.status.success());
    assert!(begin.elapsed() >= BUSY, "it did not wait for the answer");
    assert!(
        answered
            .join()
            .unwrap()
            .starts_with("POST /api/v1/git-wishes")
    );
}
