//! Exercise the real discovery, saved preference, and PTY with isolated shell scripts.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use common::TestRepo;
use owo_git_engine::hidden::hide;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

const SHELL_TEST: &str = "OWO_CHOOSE_SHELL_TEST_HOME";

fn script(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[tokio::test]
async fn launches_two_shells_and_falls_back_after_removal() {
    // Change the environment only for this process, without racing other tests.
    let Some(home) = std::env::var_os(SHELL_TEST) else {
        let home = tempfile::tempdir().unwrap();
        let tools = home.path().join("bin");
        fs::create_dir(&tools).unwrap();
        let first = tools.join("owo-system-sh");
        script(
            &first,
            "#!/bin/sh\nprintf 'system ready\\n'\nexec /bin/sh\n",
        );
        script(
            &tools.join("fish"),
            "#!/bin/sh\nprintf 'fish %s ready\\n' \"$1\"\nexec /bin/sh\n",
        );
        let path = std::env::var_os("PATH").unwrap_or_default();
        let paths =
            std::env::join_paths(std::iter::once(tools).chain(std::env::split_paths(&path)))
                .unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        let status = hide(&mut command)
            .args([
                "--exact",
                "launches_two_shells_and_falls_back_after_removal",
                "--nocapture",
            ])
            .env(SHELL_TEST, home.path())
            .env("SHELL", first)
            .env("PATH", paths)
            .env("LC_ALL", "C")
            .env_remove("ENV")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    };

    let home = Path::new(&home);
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    let repo = TestRepo::new();
    let project = workspace.add(&repo.path).await.unwrap();
    let choices = workspace.terminal_shells().unwrap();
    assert_eq!(choices.system.as_deref(), Some("owo-system-sh"));
    assert_eq!(choices.preferred, None);
    let fish = choices
        .available
        .iter()
        .find(|shell| shell.name == "fish")
        .unwrap()
        .id;
    workspace.save_terminal_shell(Some(fish)).unwrap();
    let system = choices
        .available
        .iter()
        .find(|shell| shell.name == "owo-system-sh")
        .unwrap()
        .id;

    for (once, name, marker) in [
        (None, "fish", "fish --login ready"),
        (Some(system), "owo-system-sh", "system ready"),
    ] {
        let view = workspace
            .open_terminal_with(&project.id, 80, 24, once)
            .unwrap();
        assert_eq!(view.shell, name);
        assert!(!view.fallback);
        let terminal = workspace.terminal(&project.id, &view.id).unwrap();
        terminal
            .write("printf '界%s😀 %s\\n' 面 \"$(pwd)\"\n")
            .unwrap();
        tokio::time::timeout(Duration::from_secs(8), async {
            let mut at = 0;
            let mut output = Vec::new();
            while let Some((bytes, end)) = terminal.read(at).await {
                at = end;
                output.extend(bytes);
                let text = String::from_utf8_lossy(&output);
                if text.contains(marker)
                    && text.contains(&format!("界面😀 {}", repo.path.display()))
                {
                    return;
                }
            }
            panic!("terminal ended before showing the expected output");
        })
        .await
        .unwrap();
        workspace.close_terminal(&project.id, &view.id).unwrap();
    }

    // Some developer machines already have fish. Move the saved preference to
    // the unique fixture, then remove it while SHELL falls back to /bin/sh.
    workspace.save_terminal_shell(Some(system)).unwrap();
    fs::remove_file(home.join("bin").join("owo-system-sh")).unwrap();
    assert!(
        workspace
            .open_terminal_with(&project.id, 80, 24, Some(system))
            .is_err()
    );
    let recovered = workspace.open_terminal(&project.id, 80, 24).unwrap();
    assert_eq!(recovered.shell, "sh");
    assert!(recovered.fallback);
    assert_eq!(workspace.terminals(&project.id).unwrap()[0].shell, "sh");
    let terminal = workspace.terminal(&project.id, &recovered.id).unwrap();
    terminal.write("sleep 60 & echo $! > child.pid\n").unwrap();
    let child = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            if let Ok(text) = fs::read_to_string(repo.path.join("child.pid"))
                && let Ok(pid) = text.trim().parse::<u32>()
            {
                return format!("/proc/{pid}/stat");
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    workspace.close_all_terminals();
    assert!(!workspace.has_running_terminals());
    assert_eq!(
        workspace
            .open_terminal(&project.id, 80, 24)
            .unwrap_err()
            .code,
        "cancelled",
    );
    tokio::time::timeout(Duration::from_secs(8), async {
        while fs::read_to_string(&child).is_ok_and(|text| !text.contains(") Z ")) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}
