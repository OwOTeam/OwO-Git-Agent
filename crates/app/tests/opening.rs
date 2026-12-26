//! What people learn who open the program from the menu of the system: nobody
//! sees there what is printed. The starter for Windows has its own check in
//! `scripts/windows/no-consoles.ps1`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// Opens the program without a terminal and returns the message that was shown.
fn opened(folder: &Path, port: u16, options: &[&str], paths: &str) -> String {
    let (speaker, shown) = (folder.join("speaker"), folder.join("shown"));
    let script = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", shown.display());
    std::fs::write(&speaker, script).unwrap();
    std::fs::set_permissions(&speaker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_owo-git-agent"))
        .args(options)
        .env("PATH", paths)
        .env("OWO_GIT_AGENT_HOME", folder.join("home"))
        .env("OWO_GIT_AGENT_PORT", port.to_string())
        .env("OWO_GIT_AGENT_SPEAKER", &speaker)
        .output()
        .unwrap();
    assert!(!output.status.success());
    std::fs::read_to_string(shown).unwrap_or_default()
}

#[test]
fn says_that_git_is_missing_and_where_to_get_it() {
    let folder = tempfile::tempdir().unwrap();
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let nowhere = folder.path().join("nowhere");
    let nowhere = nowhere.to_str().unwrap();
    // At the start of the system it does not get in the way, but can be found.
    assert_eq!(
        opened(folder.path(), port, &["open", "--in-tray"], nowhere),
        ""
    );
    let logs = std::fs::read_dir(folder.path().join("home/logs")).unwrap();
    let logs: String = logs
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .collect();
    assert!(logs.contains("git_not_found"), "{logs}");

    let shown = opened(folder.path(), port, &[], nowhere);
    assert!(
        shown.starts_with("OwO! Git Agent (Community)\nGit is not installed"),
        "{shown}"
    );
    assert!(shown.contains("https://git-scm.com/downloads"), "{shown}");
}

#[test]
fn says_that_something_else_uses_the_port() {
    let folder = tempfile::tempdir().unwrap();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = other.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for connection in other.incoming() {
            let answer = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nhi";
            let _ = connection.unwrap().write_all(answer);
        }
    });
    let shown = opened(folder.path(), port, &["open"], "/usr/bin:/bin");
    assert!(shown.contains("Another program uses the port"), "{shown}");
    let place = format!("Port {port}: ");
    assert!(
        shown.contains(&place) && shown.contains("OWO_GIT_AGENT_PORT"),
        "{shown}"
    );
}
