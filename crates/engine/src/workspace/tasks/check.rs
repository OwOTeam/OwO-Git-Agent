//! After a task, the check of the project runs, such as its tests. What fails
//! goes back to the agent, but only as often as the user allows.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::model::RepoEntry;
use owo_git_domain::redact::Masked;
use owo_git_domain::task::{Outcome, State, Step, check_failed};
use tokio::process::{Child, Command};
use tokio::sync::Notify;

use super::super::Workspace;
use super::live::Live;
use crate::agents::{Pushing, command};
use crate::error::{EngineError, Result};
use crate::hidden::hide;

const TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// The end says what went wrong.
const SENT_CHARS: usize = 12_000;
const KEPT_CHARS: usize = 4_000;
const READ_BYTES: u64 = 200_000;

enum End {
    Passed,
    Failed(String),
    Stopped,
}

impl Workspace {
    /// Returns what to say to the agent if it should try again.
    pub(super) async fn check_task(&self, repo: &RepoEntry, live: &Live) -> Option<String> {
        let task = live.task();
        let (Some(check), State::Working) = (task.check, task.state) else {
            return None;
        };
        let folder = task
            .tree
            .map_or_else(|| repo.path.clone().into(), |tree| tree.folder);
        let stop = Arc::new(Notify::new());
        live.checks_with(Some(Arc::clone(&stop)));
        let step = Step::Check {
            command: check.command.clone(),
            output: String::new(),
            outcome: Outcome::Running,
        };
        let begun = live.change(|task| task.steps.push(step));
        let end = match begun {
            Ok(()) => run(&check.command, &folder, &stop).await,
            Err(error) => Err(error),
        };
        live.checks_with(None);
        let again = matches!(end, Ok(End::Failed(_))) && task.tries < check.rounds;
        let (result, text) = match end {
            Ok(End::Passed) => (Outcome::Done, String::new()),
            Ok(End::Stopped) => (Outcome::Refused, String::new()),
            Ok(End::Failed(text)) => (Outcome::Failed, Masked::default().mask(&text)),
            Err(error) => (Outcome::Failed, error.to_string()),
        };
        let changed = live.change(|task| {
            if let Some(Step::Check {
                output, outcome, ..
            }) = task.steps.last_mut()
            {
                *output = end_of(&text, KEPT_CHARS);
                *outcome = result;
            }
            if again {
                task.tries += 1;
            } else if result == Outcome::Refused {
                task.state = State::Stopped;
            } else {
                task.state = State::Ready;
            }
        });
        if let Err(error) = changed {
            tracing::warn!(%error, "check not written down");
        }
        tracing::info!(passed = result == Outcome::Done, again, "check of a task");
        again.then(|| check_failed(&check.command, &end_of(&text, SENT_CHARS)))
    }
}

async fn run(line: &str, folder: &Path, stop: &Notify) -> Result<End> {
    // One file for both, so that the messages keep their order.
    let mut file = tempfile::tempfile()?;
    let mut command = shell(line, folder);
    command
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(file.try_clone()?)
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|error| EngineError::new("task_check_failed", error.to_string()))?;
    let status = tokio::select! {
        status = child.wait() => Some(status?),
        () = stop.notified() => {
            end_all(&mut child).await;
            return Ok(End::Stopped);
        }
        () = tokio::time::sleep(TIMEOUT) => {
            end_all(&mut child).await;
            None
        }
    };
    if status.is_some_and(|status| status.success()) {
        return Ok(End::Passed);
    }
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(READ_BYTES)))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    match status.map(|status| status.code()) {
        Some(Some(code)) => text.push_str(&format!("\n[exit code {code}]")),
        Some(None) => text.push_str("\n[ended by the system]"),
        None => text.push_str("\n[stopped after 30 minutes]"),
    }
    Ok(End::Failed(text))
}

/// The shell of the user, with its settings: a service from the menu does not
/// know where `cargo` or `npm` are.
fn shell(line: &str, folder: &Path) -> Command {
    let (program, args) = if cfg!(windows) {
        ("cmd".into(), ["/D", "/S", "/C"].as_slice())
    } else {
        match std::env::var_os("SHELL").filter(|shell| !shell.is_empty()) {
            Some(shell) => (shell, ["-l", "-c"].as_slice()),
            None => ("sh".into(), ["-c"].as_slice()),
        }
    };
    let mut command = command(Path::new(&program), folder, &Pushing::Allowed);
    command.args(args).arg(line);
    command
}

/// The shell has started others, and they would go on without it.
async fn end_all(child: &mut Child) {
    if let Some(id) = child.id() {
        let (program, args) = if cfg!(windows) {
            (
                "taskkill",
                vec!["/T".to_owned(), "/F".into(), "/PID".into(), id.to_string()],
            )
        } else {
            (
                "kill",
                vec!["-KILL".to_owned(), "--".into(), format!("-{id}")],
            )
        };
        let mut all = Command::new(program);
        hide(all.as_std_mut());
        all.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let _ = all.status().await;
    }
    let _ = child.kill().await;
}

fn end_of(text: &str, most: usize) -> String {
    let letters = text.chars().count();
    text.chars().skip(letters.saturating_sub(most)).collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn tells_the_end_of_what_failed_and_stops_everything() {
        let folder = tempfile::tempdir().unwrap();
        let stop = Notify::new();
        let result = async |line: &str| run(line, folder.path(), &stop).await.unwrap();
        assert!(matches!(result("true").await, End::Passed));
        let End::Failed(text) = result("echo one; echo two >&2; exit 3").await else {
            panic!("it passed");
        };
        assert!(
            text.contains("one\ntwo\n") && text.ends_with("[exit code 3]"),
            "{text}"
        );
        stop.notify_one();
        let begun = std::time::Instant::now();
        assert!(matches!(
            result("sleep 30 & sleep 30; wait").await,
            End::Stopped
        ));
        assert!(begun.elapsed() < Duration::from_secs(5));
    }
}
