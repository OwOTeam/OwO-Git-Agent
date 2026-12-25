//! A command and everything it has started.
//!
//! The number of a process is given to another one later, so a process is only
//! the same if it also started at the same time.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use owo_git_domain::queue::Process;
use tokio::process::Child;

use crate::hidden::hide;

/// Time to put things in order after being asked to end.
pub(crate) const GRACE: Duration = Duration::from_secs(8);
const LOOK: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    process: Process,
    parent: u32,
    /// Everything that is started together, such as both sides of a pipe.
    group: u32,
}

/// What `kill` calls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signal {
    Interrupt,
    End,
    HangUp,
    /// It has no time to put things in order.
    Kill,
}

/// `None` if it has ended, or if the system cannot say. On Windows, a place
/// in the line is therefore free as soon as the waiting program is gone.
pub(crate) fn identity(id: u32) -> Option<Process> {
    let mut all = all().into_iter();
    all.find(|found| found.process.id == id)
        .map(|found| found.process)
}

/// Asks a command and all it has started to end, and remembers whom it asked.
pub(crate) struct Ending {
    id: u32,
    mark: Option<String>,
    asked: Vec<Process>,
    until: Instant,
}

impl Ending {
    /// Only while the command has not been waited for: until then, nobody else
    /// gets its number.
    ///
    /// `mark` is in the environment of the command and of what it starts, and
    /// of nobody else.
    pub(crate) fn ask(id: u32, mark: Option<String>, signal: Signal) -> Self {
        let asked = family(id, mark.as_deref());
        send(name(signal), &asked, id);
        Ending {
            id,
            mark,
            asked,
            until: Instant::now() + GRACE,
        }
    }

    pub(crate) fn is_overdue(&self) -> bool {
        Instant::now() >= self.until
    }

    /// Whoever has not listened, and what has been started since. As `ask`,
    /// only while nobody has waited for the command.
    pub(crate) fn force(&mut self) {
        let new = family(self.id, self.mark.as_deref());
        self.asked.extend(new);
        self.force_left();
    }

    fn force_left(&mut self) {
        self.asked = below(self.left(), &all());
        send("KILL", &self.asked, self.id);
    }

    /// The command itself has ended. Waits for the others, because they still
    /// use the computer.
    pub(crate) async fn finish(mut self) {
        while !self.left().is_empty() {
            if self.is_overdue() {
                return self.force_left();
            }
            tokio::time::sleep(LOOK).await;
        }
    }

    /// For whoever cannot wait, for example because this program ends. Then
    /// everybody was at least asked.
    pub(crate) fn finish_alone(mut self, mut child: Child) {
        let wait = move || {
            loop {
                let runs = matches!(child.try_wait(), Ok(None));
                if !runs && self.left().is_empty() {
                    return;
                }
                if self.is_overdue() {
                    return if runs {
                        self.force()
                    } else {
                        self.force_left()
                    };
                }
                std::thread::sleep(LOOK);
            }
        };
        // Without a thread, `child` is dropped, and that ends it by force.
        let _ = std::thread::Builder::new().spawn(wait);
    }

    fn left(&self) -> Vec<Process> {
        let all = all();
        let runs = |one: &Process| all.iter().any(|found| found.process == *one);
        self.asked.iter().filter(|one| runs(one)).cloned().collect()
    }
}

/// The command and all that belong to it.
///
/// Whoever has lost its parent, such as the server in `(server &)`, is only
/// found by its group. A check has a group of its own. A command at a terminal
/// has that of this program, and others can be in it, too: there, only those
/// count that have the mark.
fn family(id: u32, mark: Option<&str>) -> Vec<Process> {
    let all = all();
    let own = std::process::id();
    let group_of = |id: u32| all.iter().find(|one| one.process.id == id);
    let ours = group_of(own).map(|one| one.group);
    let belongs = |one: &&Found| {
        one.process.id == id
            || one.group == id
            || Some(one.group) == ours && mark.is_some_and(|mark| has(one.process.id, mark))
    };
    let family = all.iter().filter(belongs).map(|one| one.process.clone());
    below(family.collect(), &all)
}

/// Whether a line like this is in the environment with which it was started.
#[cfg(target_os = "linux")]
fn has(id: u32, mark: &str) -> bool {
    let all = std::fs::read(format!("/proc/{id}/environ")).unwrap_or_default();
    all.split(|byte| *byte == 0)
        .any(|line| line == mark.as_bytes())
}

/// Other systems do not say so in a way that can be relied on.
#[cfg(not(target_os = "linux"))]
fn has(_id: u32, _mark: &str) -> bool {
    false
}

/// They and all that come from them.
fn below(mut family: Vec<Process>, all: &[Found]) -> Vec<Process> {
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
    hide(command).stdin(Stdio::null());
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
        group: fields.get(2)?.parse().ok()?,
    })
}

#[cfg(all(unix, not(target_os = "linux")))]
fn all() -> Vec<Found> {
    let mut command = Command::new("ps");
    command.args(["-A", "-o", "pid=,ppid=,pgid=,stat=,lstart="]);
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
    let group = words.next()?.parse().ok()?;
    if words.next()?.starts_with('Z') {
        return None;
    }
    let started = words.collect::<Vec<_>>().join(" ");
    let process = Process { id, started };
    Some(Found {
        process,
        parent,
        group,
    })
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
        assert_eq!((found.parent, found.group), (7, 42));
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
        let mut ending = Ending::ask(id, None, Signal::End);
        assert!(ending.asked.len() >= 2);
        child.wait().await.unwrap();
        assert!(!ending.left().is_empty());
        ending.until = Instant::now();
        let asked = ending.asked.clone();
        ending.finish().await;
        tokio::time::sleep(LOOK).await;
        let rest = Ending {
            id,
            mark: None,
            asked,
            until: Instant::now(),
        };
        assert_eq!(rest.left(), []);
    }

    /// `(server &)`: its parent is gone at once, but it keeps the port.
    #[tokio::test]
    async fn ends_what_has_lost_its_parent() {
        for alone in [true, false] {
            let mark = format!("{}=test-{}", crate::queue::INSIDE, std::process::id());
            let (name, value) = mark.split_once('=').unwrap();
            let mut command = tokio::process::Command::new("sh");
            command
                .args(["-c", "(sleep 60 & echo $!); sleep 60"])
                .env(name, value)
                .stdout(Stdio::piped());
            if alone {
                command.process_group(0);
            }
            let mut child = command.spawn().unwrap();
            let output = tokio::io::BufReader::new(child.stdout.take().unwrap());
            let mut lines = tokio::io::AsyncBufReadExt::lines(output);
            let server = lines.next_line().await.unwrap().unwrap().parse().unwrap();
            let id = child.id().unwrap();
            let found = all().into_iter().find(|one| one.process.id == server);
            assert_ne!(found.unwrap().parent, id);
            let ending = Ending::ask(id, Some(mark.clone()), Signal::End);
            child.wait().await.unwrap();
            ending.finish().await;
            assert_eq!(identity(server), None, "alone: {alone}");
        }
    }
}
