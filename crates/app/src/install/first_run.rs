//! On Windows, the virus scanner reads a new program from start to end before it
//! runs for the first time. On a slow computer nothing happens for almost a
//! minute after the click then, as if it had not been noticed. So every program
//! runs once while it is installed, where people expect to wait.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use owo_git_engine::hidden::hide;

use super::desktop;

/// Whatever is not ready by then gets ready at the first start, as before.
const READY_WITHIN: Duration = Duration::from_secs(120);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Runs them at the same time. That one of them fails is not the business of
/// the installation: it shows, and says why, when somebody opens it.
pub fn get_ready(programs: &[&Path], shell: Option<&Path>) {
    println!("Getting it ready, so that it opens quickly ...");
    let data = std::env::temp_dir().join(format!("owo-git-agent-first-{}", std::process::id()));
    let mut started: Vec<Child> = Vec::new();
    for program in programs {
        started.extend(quietly(Command::new(program).arg("--version")));
    }
    if let Some(shell) = shell {
        // It ends at once. In a folder of its own, because it would close the
        // window that is open otherwise.
        let mut command = Command::new(desktop::program_in(shell));
        command.arg("--leave");
        command.arg(format!("--data={}", data.display()));
        started.extend(quietly(&mut command));
    }
    let end = Instant::now() + READY_WITHIN;
    for mut child in started {
        while Instant::now() < end && matches!(child.try_wait(), Ok(None)) {
            std::thread::sleep(LOOK_AGAIN);
        }
    }
    let _ = super::patiently(|| match std::fs::remove_dir_all(&data) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    });
}

fn quietly(command: &mut Command) -> Option<Child> {
    let command = hide(command).stdin(Stdio::null());
    let command = command.stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().ok()
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn runs_every_program_once_and_does_not_mind_a_missing_one() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("program");
        let called = folder.path().join("called");
        let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 1\n", called.display());
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        get_ready(&[&program, &folder.path().join("missing")], None);
        assert_eq!(std::fs::read_to_string(called).unwrap(), "--version\n");
    }
}
