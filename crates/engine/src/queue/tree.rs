//! A command and everything it has started.
//!
//! The number of a process is given to another one later, so a process is only
//! the same if it also started at the same time.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use owo_git_domain::queue::Process;

/// Time to put things in order after being asked to end.
pub(super) const GRACE: Duration = Duration::from_secs(8);
const LOOK: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    process: Process,
    parent: u32,
}

/// What `kill` calls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signal {
    Interrupt,
    End,
    HangUp,
    /// It has no time to put things in order.
    Kill,
}

/// `None` if it has ended, or if the system cannot say. On Windows, a place
/// in the line is therefore free as soon as the waiting program is gone.
pub(super) fn identity(id: u32) -> Option<Process> {
    let mut all = all().into_iter();
    all.find(|found| found.process.id == id)
        .map(|found| found.process)
}

/// Asks a command and all it has started to end, and remembers whom it asked.
pub(super) struct Ending {
    id: u32,
    asked: Vec<Process>,
    until: Instant,
}

impl Ending {
    /// Only while the command has not been waited for: until then, nobody else
    /// gets its number.
    pub(super) fn ask(id: u32, signal: Signal) -> Self {
        let asked = below(identity(id));
        send(name(signal), &asked, id);
        Ending {
            id,
            asked,
            until: Instant::now() + GRACE,
        }
    }

    pub(super) fn is_overdue(&self) -> bool {
        Instant::now() >= self.until
    }

    /// Whoever has not listened, and what has been started since.
    pub(super) fn force(&mut self) {
        let left = self.left();
        let new = left.iter().flat_map(|one| below(Some(one.clone())));
        let new: Vec<Process> = new.filter(|one| !left.contains(one)).collect();
        self.asked.extend(new);
        send("KILL", &self.left(), self.id);
    }

    /// The command itself has ended. Waits for the others, because they still
    /// use the computer.
    pub(super) async fn finish(mut self) {
        while !self.left().is_empty() {
            if self.is_overdue() {
                return self.force();
            }
            tokio::time::sleep(LOOK).await;
        }
    }

    fn left(&self) -> Vec<Process> {
        let all = all();
        let runs = |one: &Process| all.iter().any(|found| found.process == *one);
        self.asked.iter().filter(|one| runs(one)).cloned().collect()
    }
}

/// The process and all that come from it.
fn below(root: Option<Process>) -> Vec<Process> {
    let all = all();
    let runs = |root: &Process| all.iter().any(|found| found.process == *root);
    let mut family: Vec<Process> = root.into_iter().filter(runs).collect();
    let mut at = 0;
    while let Some(parent) = family.get(at).map(|one| one.id) {
        let children = all.iter().filter(|found| found.parent == parent);
        let new = children.map(|found| found.process.clone());
        let new: Vec<Process> = new.filter(|one| !family.contains(one)).collect();
        family.extend(new);
        at += 1;
    }
    family
}

fn name(signal: Signal) -> &'static str {
    match signal {
        Signal::Interrupt => "INT",
        Signal::End => "TERM",
        Signal::HangUp => "HUP",
        Signal::Kill => "KILL",
    }
}

#[cfg(unix)]
fn send(signal: &str, to: &[Process], _root: u32) {
    if to.is_empty() {
        return;
    }
    let mut command = Command::new("kill");
    command.arg(format!("-{signal}"));
    command.args(to.iter().map(|one| one.id.to_string()));
    quietly(&mut command);
}

/// Programs without a window cannot be asked there, only ended.
#[cfg(windows)]
fn send(_signal: &str, _to: &[Process], root: u32) {
    let mut command = Command::new("taskkill");
    command.args(["/T", "/F", "/PID", &root.to_string()]);
    quietly(&mut command);
}

fn quietly(command: &mut Command) {
    command.stdin(Stdio::null());
    let _ = command.stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Everything that runs on this computer, without those that have ended and
/// are only waiting for somebody to notice.
#[cfg(target_os = "linux")]
fn all() -> Vec<Found> {
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let ids = entries.filter_map(|entry| entry.file_name().to_str()?.parse().ok());
    ids.filter_map(|id: u32| {
        let text = std::fs::read(format!("/proc/{id}/stat")).ok()?;
        from_stat(id, &String::from_utf8_lossy(&text))
    })
    .collect()
}

/// The name comes in brackets and can contain anything, so the rest starts
/// after the last one.
#[cfg(target_os = "linux")]
fn from_stat(id: u32, text: &str) -> Option<Found> {
    let (_, rest) = text.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    if matches!(*fields.first()?, "Z" | "X") {
        return None;
    }
    Some(Found {
        process: Process {
            id,
            // Since the computer was started, in very small steps.
            started: (*fields.get(19)?).to_owned(),
        },
        parent: fields.get(1)?.parse().ok()?,
    })
}

#[cfg(all(unix, not(target_os = "linux")))]
fn all() -> Vec<Found> {
    let mut command = Command::new("ps");
    command.args(["-A", "-o", "pid=,ppid=,stat=,lstart="]);
    // The same text for everybody who compares it.
    command.env("LC_ALL", "C").env("TZ", "UTC");
    let output = command.stdin(Stdio::null()).stderr(Stdio::null()).output();
    let text = output.map(|output| output.stdout).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .lines()
        .filter_map(from_ps)
        .collect()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn from_ps(line: &str) -> Option<Found> {
    let mut words = line.split_whitespace();
    let id = words.next()?.parse().ok()?;
    let parent = words.next()?.parse().ok()?;
    if words.next()?.starts_with('Z') {
        return None;
    }
    let started = words.collect::<Vec<_>>().join(" ");
    let process = Process { id, started };
    Some(Found { process, parent })
}

#[cfg(windows)]
fn all() -> Vec<Found> {
    Vec::new()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_system_says() {
        let text = "42 (a) b (c) S 7 42 7 34816 42 4194304 1 0 0 0 0 0 0 0 20 0 1 0 987654 1 2 3";
        let found = from_stat(42, text).unwrap();
        assert_eq!(found.parent, 7);
        assert_eq!(found.process.started, "987654");
        assert_eq!(from_stat(42, &text.replace(" S ", " Z ")), None);
        assert_eq!(from_stat(42, "42 (cut off"), None);
        let own = std::process::id();
        assert_eq!(identity(own), identity(own));
        assert!(identity(own).is_some());
    }

    #[tokio::test]
    async fn ends_everything_a_command_has_started() {
        // One of them does not listen.
        let script = "sh -c 'trap \"\" TERM; echo ready; while :; do sleep 0.05; done' & wait";
        let mut child = tokio::process::Command::new("sh")
            .args(["-c", script])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let id = child.id().unwrap();
        let mut ready = [0; 5];
        let mut output = child.stdout.take().unwrap();
        tokio::io::AsyncReadExt::read_exact(&mut output, &mut ready)
            .await
            .unwrap();
        let mut ending = Ending::ask(id, Signal::End);
        assert!(ending.asked.len() >= 2);
        child.wait().await.unwrap();
        assert!(!ending.left().is_empty());
        ending.until = Instant::now();
        let asked = ending.asked.clone();
        ending.finish().await;
        tokio::time::sleep(LOOK).await;
        let rest = Ending {
            id,
            asked,
            until: Instant::now(),
        };
        assert_eq!(rest.left(), []);
    }
}
