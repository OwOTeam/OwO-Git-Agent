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
    opened_in("C", folder, port, options, paths)
}

/// The same on a computer in another language. What is printed is always English.
fn opened_in(language: &str, folder: &Path, port: u16, options: &[&str], paths: &str) -> String {
    let (speaker, shown) = (folder.join("speaker"), folder.join("shown"));
    let script = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", shown.display());
    std::fs::write(&speaker, script).unwrap();
    std::fs::set_permissions(&speaker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_owo-git-agent"))
        .args(options)
        .env("PATH", paths)
        .env("LC_ALL", language)
        // A wish of whoever runs the tests would come first.
        .env_remove("LANGUAGE")
        .env("OWO_GIT_AGENT_HOME", folder.join("home"))
        .env("OWO_GIT_AGENT_PORT", port.to_string())
        .env("OWO_GIT_AGENT_SPEAKER", &speaker)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let printed = String::from_utf8_lossy(&output.stderr);
    let printed = printed.split("error: ").last().unwrap_or_default();
    assert!(printed.is_ascii() && printed.contains(" ("), "{printed}");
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

    // In the language of the system, and in English for all others.
    for (language, words, advice) in [
        (
            "zh_CN.UTF-8",
            "没有安装 Git，",
            "请从 https://git-scm.com/downloads ",
        ),
        (
            "de_AT.UTF-8",
            "Git ist nicht installiert ",
            "Du bekommst es unter https://git-scm.com/downloads. ",
        ),
        ("fr_FR.UTF-8", "Git is not installed ", "Get it from "),
    ] {
        let shown = opened_in(language, folder.path(), port, &[], nowhere);
        let start = format!("OwO! Git Agent (Community)\n{words}");
        assert!(shown.starts_with(&start), "{language}: {shown}");
        assert!(
            shown.contains(&format!("\n{advice}")),
            "{language}: {shown}"
        );
    }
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
    let shown = opened_in(
        "zh_CN.UTF-8",
        folder.path(),
        port,
        &["open"],
        "/usr/bin:/bin",
    );
    assert!(shown.contains("端口被另一个程序占用了"), "{shown}");
    assert!(shown.contains(&format!("\n端口 {port}：")), "{shown}");
}
