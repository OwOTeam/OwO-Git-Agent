//! After a task, the check of the project runs, such as its tests. What fails
//! goes back to the agent, but only as often as the user allows.

use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use owo_git_domain::model::RepoEntry;
use owo_git_domain::queue::{End, Importance, Who};
use owo_git_domain::redact::Masked;
use owo_git_domain::task::{Outcome, State, Step, check_failed};
use tokio::process::Command;
use tokio::sync::Notify;

use super::super::{Workspace, lock};
use super::live::Live;
use crate::agents::{Pushing, command};
use crate::error::{EngineError, Result};
use crate::queue::{Caller, Line, Notice, Request, Reuse, Wishes};

const TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// The end says what went wrong.
const SENT_CHARS: usize = 12_000;
const KEPT_CHARS: usize = 4_000;
const READ_BYTES: u64 = 200_000;

enum Checked {
    /// With a note if it was not run again.
    Passed(String),
    Failed {
        text: String,
        /// So the agent can do something about it.
        by_code: bool,
    },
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
        if self
            .tasks
            .stopping
            .load(std::sync::atomic::Ordering::Acquire)
            || live
                .stop_requested
                .load(std::sync::atomic::Ordering::Acquire)
        {
            live.checks_with(None);
            let _ = live.change(|task| task.state = State::Stopped);
            return None;
        }
        let step = Step::Check {
            command: check.command.clone(),
            output: String::new(),
            outcome: Outcome::Running,
        };
        let begun = live.change(|task| task.steps.push(step));
        let end = match begun {
            Ok(()) => {
                run(
                    &self.queue,
                    &check.command,
                    &folder,
                    stop,
                    task.route.is_some(),
                )
                .await
            }
            Err(error) => Err(error),
        };
        live.checks_with(None);
        let by_code = matches!(end, Ok(Checked::Failed { by_code: true, .. }));
        let again = by_code && task.tries < check.rounds;
        let (result, text) = match end {
            Ok(Checked::Passed(note)) => (Outcome::Done, note),
            Ok(Checked::Stopped) => (Outcome::Refused, String::new()),
            Ok(Checked::Failed { text, .. }) => (Outcome::Failed, Masked::default().mask(&text)),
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

/// Heavy work of everybody waits in one line, and so does this.
async fn run(
    line: &Line,
    check: &str,
    folder: &Path,
    stop: Arc<Notify>,
    routed: bool,
) -> Result<Checked> {
    // One file for both, so that the messages keep their order.
    let file = tempfile::tempfile()?;
    let request = Request {
        words: words(check),
        folder: folder.to_owned(),
        importance: Importance::Normal,
        who: Who::Check,
        name: None,
    };
    let wishes = Wishes {
        limit: Some(TIMEOUT),
        reuse: Reuse::Checks,
        repeat: true,
        space: None,
    };
    let output = || file.try_clone().map_or_else(|_| Stdio::null(), Stdio::from);
    let command = || {
        // Only the last try counts.
        let _ = file.set_len(0);
        let _ = (&file).seek(SeekFrom::Start(0));
        let mut command = shell(check, folder, routed);
        command
            .stdin(Stdio::null())
            .stdout(output())
            .stderr(output())
            .kill_on_drop(true);
        #[cfg(unix)]
        command.process_group(0);
        command
    };
    let said = Mutex::new(Said::default());
    let caller = Caller::program(stop);
    let ending = line.run(&request, wishes, caller, command, |notice| {
        lock(&said).hear(&notice);
    });
    let ending = ending.await?;
    let said = said.into_inner().unwrap_or_else(PoisonError::into_inner);
    if let Some(error) = said.problem {
        return Err(EngineError::new("task_check_failed", error));
    }
    // What hangs twice probably hangs because of the code. A full disk is
    // nothing that an agent should try to repair.
    let (last, by_code) = match ending.end {
        Some(End::Passed) => return Ok(Checked::Passed(said.note)),
        Some(End::Cancelled) => return Ok(Checked::Stopped),
        None if said.note.is_empty() => return Ok(Checked::Stopped),
        Some(End::Failed) => (format!("exit code {}", ending.code), true),
        Some(End::TimedOut) => ("stopped after 30 minutes".to_owned(), true),
        Some(End::NoSpace | End::Interrupted) | None => (said.note, false),
    };
    let text = last_part(&file)?;
    Ok(Checked::Failed {
        text: format!("{text}\n[{last}]"),
        by_code,
    })
}

fn last_part(mut file: &File) -> Result<String> {
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(READ_BYTES)))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// What the line has said about a check, as far as it belongs to the result.
#[derive(Default)]
struct Said {
    note: String,
    /// The shell could not be started.
    problem: Option<String>,
}

impl Said {
    fn hear(&mut self, notice: &Notice) {
        let note = match notice {
            Notice::Passed { ago, .. } => {
                let minutes = ago / 60 + 1;
                format!("not run again: it passed on this commit, less than {minutes} min ago")
            }
            Notice::NoSpaceCame => "not run: there was not enough space on the disk".to_owned(),
            Notice::SaysNothing { end, again: false } => match end {
                End::NoSpace => "there was no space left on the disk".to_owned(),
                _ => "something else ended it".to_owned(),
            },
            Notice::CannotStart(error) => {
                self.problem = Some(error.to_string());
                return;
            }
            _ => return,
        };
        self.note = note;
    }
}

/// As the line shows it, and as it is typed in a terminal, so that the times of
/// both help each other. What only a shell understands stays in one piece.
fn words(check: &str) -> Vec<OsString> {
    if check.contains(|c: char| "&|;<>()$`\\\"'*?[]{}#~!\n".contains(c)) {
        return ["sh", "-c", check].map(OsString::from).into();
    }
    check.split_whitespace().map(OsString::from).collect()
}

/// The shell of the user, with its settings: a service from the menu does not
/// know where `cargo` or `npm` are.
fn shell(line: &str, folder: &Path, routed: bool) -> Command {
    let (program, args) = if routed && !cfg!(windows) {
        ("/bin/sh".into(), ["-c"].as_slice())
    } else if cfg!(windows) {
        ("cmd".into(), ["/D", "/S", "/C"].as_slice())
    } else {
        match std::env::var_os("SHELL").filter(|shell| !shell.is_empty()) {
            Some(shell) => (shell, ["-l", "-c"].as_slice()),
            None => ("sh".into(), ["-c"].as_slice()),
        }
    };
    let mut command = command(Path::new(&program), folder, &Pushing::Allowed);
    if routed {
        command
            .env_clear()
            .envs(std::env::vars_os().filter(|(k, _)| super::super::relay::core_name(k)));
    }
    command.args(args).arg(line);
    command
}

fn end_of(text: &str, most: usize) -> String {
    let letters = text.chars().count();
    text.chars().skip(letters.saturating_sub(most)).collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::store::Home;

    #[tokio::test]
    async fn tells_the_end_of_what_failed_and_stops_everything() {
        let folder = tempfile::tempdir().unwrap();
        let line = Line::of(&Home::isolated_in(folder.path().join("home")));
        let stop = Arc::<Notify>::default();
        let result = async |check: &str| {
            let run = run(&line, check, folder.path(), Arc::clone(&stop), false);
            run.await.unwrap()
        };
        assert!(matches!(result("true").await, Checked::Passed(note) if note.is_empty()));
        let failed = result("echo one; echo two >&2; exit 3").await;
        let Checked::Failed { text, by_code } = failed else {
            panic!("it passed");
        };
        assert!(
            by_code && text.contains("one\ntwo\n") && text.ends_with("[exit code 3]"),
            "{text}"
        );
        stop.notify_one();
        let begun = std::time::Instant::now();
        assert!(matches!(
            result("sleep 30 & sleep 30; wait").await,
            Checked::Stopped
        ));
        assert!(begun.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn stops_a_server_that_the_check_has_left_behind() {
        let folder = tempfile::tempdir().unwrap();
        let line = Line::of(&Home::isolated_in(folder.path().join("home")));
        let stop = Arc::<Notify>::default();
        let check = "(sleep 60 & echo $! > server); sleep 60";
        let server = folder.path().join("server");
        let stopped = async {
            while !std::fs::read_to_string(&server).is_ok_and(|id| id.ends_with('\n')) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            stop.notify_one();
        };
        let run = run(&line, check, folder.path(), Arc::clone(&stop), false);
        let (checked, ()) = tokio::join!(run, stopped);
        assert!(matches!(checked.unwrap(), Checked::Stopped));
        let id = std::fs::read_to_string(&server).unwrap();
        let alive = std::process::Command::new("kill")
            .args(["-0", id.trim()])
            .output();
        assert!(!alive.unwrap().status.success());
    }

    /// Only the output of the second try is shown, and no agent is asked to
    /// repair what is not its fault.
    #[tokio::test]
    async fn an_interruption_is_tried_again_and_never_the_fault_of_the_agent() {
        let folder = tempfile::tempdir().unwrap();
        let line = Line::of(&Home::isolated_in(folder.path().join("home")));
        let check = "echo x >> tries; echo try $(wc -l < tries); kill -KILL $$";
        let failed = run(&line, check, folder.path(), Arc::default(), false);
        let Checked::Failed { text, by_code } = failed.await.unwrap() else {
            panic!("it passed");
        };
        assert!(!by_code);
        // The shell of the user may say something of its own before.
        assert!(
            text.ends_with("try 2\n\n[something else ended it]"),
            "{text}"
        );
        assert!(!text.contains("try 1"), "{text}");
    }

    #[test]
    fn a_simple_check_is_the_same_as_in_a_terminal() {
        let simple = ["cargo", "test", "-p", "shop"];
        assert_eq!(words("cargo test  -p shop"), simple);
        let both = "npm test && npm run lint";
        assert_eq!(words(both), ["sh", "-c", both]);
    }
}
