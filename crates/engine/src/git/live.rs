//! Listens to a command that talks to a remote, while it runs, and ends it
//! with everything it has started.
//!
//! Git hands the data over to other programs, such as `ssh`. Without Git they
//! go on, and a push that was given up can still arrive.

use std::process::Output;
use std::time::Duration;

use owo_git_domain::transfer::{Line, read};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::time::Instant;

use crate::error::{EngineError, Result};
use crate::transfer::{Transfer, stopped};
use crate::tree::{Ending, Signal};

/// How often to look whether everything has ended.
const LOOK: Duration = Duration::from_millis(100);

/// Everybody in a group of its own is found, even if its parent has gone.
pub(super) fn alone(command: &mut Command) {
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(not(unix))]
    let _ = command;
}

/// The output without the numbers. `limit` is how long the command may say
/// nothing: a large history over a slow line can take hours.
pub(super) async fn listen(
    mut child: Child,
    limit: Duration,
    transfer: Option<&Transfer>,
) -> Result<Output> {
    let (mut answers, mut words) = (child.stdout.take(), child.stderr.take());
    let mut running = Running(Some(child));
    // A hook can say on both how far it is.
    let (mut ear, mut other) = (Ear::new(transfer), Ear::new(transfer));
    let (mut answer, mut word) = (vec![0; 16 * 1024], vec![0; 16 * 1024]);
    let mut heard = Instant::now();
    let status = loop {
        let over = answers.is_none() && words.is_none();
        tokio::select! {
            // What has ended by itself was not stopped.
            biased;
            count = next(&mut words, &mut word), if !over => match count? {
                0 => words = None,
                count => ear.hear(&word[..count]),
            },
            count = next(&mut answers, &mut answer), if !over => match count? {
                0 => answers = None,
                count => other.hear(&answer[..count]),
            },
            status = running.wait(), if over => break status?,
            () = wish(transfer) => {
                running.end().await;
                return Err(stopped());
            }
            () = tokio::time::sleep_until(heard + limit) => {
                running.end().await;
                return Err(EngineError::code("git_timeout"));
            }
        }
        heard = Instant::now();
    };
    Ok(Output {
        status,
        stdout: other.words(),
        stderr: ear.words(),
    })
}

/// Waits forever if there is nothing more to come.
async fn next(
    source: &mut Option<impl AsyncRead + Unpin>,
    piece: &mut [u8],
) -> std::io::Result<usize> {
    match source {
        Some(source) => source.read(piece).await,
        None => std::future::pending().await,
    }
}

async fn wish(transfer: Option<&Transfer>) {
    match transfer {
        Some(transfer) => transfer.stopped().await,
        None => std::future::pending().await,
    }
}

/// Tells the numbers from the words, line by line.
struct Ear<'a> {
    transfer: Option<&'a Transfer>,
    /// The beginning of a line.
    line: Vec<u8>,
    /// The line before, if the next one takes its place.
    before: Option<Vec<u8>>,
    words: Vec<u8>,
}

impl<'a> Ear<'a> {
    fn new(transfer: Option<&'a Transfer>) -> Self {
        Ear {
            transfer,
            line: Vec::new(),
            before: None,
            words: Vec::new(),
        }
    }

    fn hear(&mut self, piece: &[u8]) {
        if let Some(transfer) = self.transfer {
            transfer.is_alive();
        }
        for byte in piece {
            match byte {
                b'\r' => self.take_line(true),
                b'\n' => self.take_line(false),
                byte => self.line.push(*byte),
            }
        }
    }

    fn take_line(&mut self, goes_on: bool) {
        let line = std::mem::take(&mut self.line);
        if let Some(before) = self.before.take()
            && !goes_on
            && is_empty(&line)
        {
            // It ended with both signs, so nothing takes its place. If it was
            // taken for a number that goes on, it is told now.
            if meaning(&before, true) != Line::Words && meaning(&before, false) == Line::Words {
                self.keep(&before);
            }
            return;
        }
        match (meaning(&line, goes_on), self.transfer) {
            (Line::Words, _) => self.keep(&line),
            (Line::Progress(progress), Some(transfer)) => transfer.hear(progress),
            (Line::AllSent, Some(transfer)) => transfer.all_sent(),
            _ => {}
        }
        self.before = goes_on.then_some(line);
    }

    fn keep(&mut self, line: &[u8]) {
        self.words.extend(line);
        self.words.push(b'\n');
    }

    fn words(mut self) -> Vec<u8> {
        if !self.line.is_empty() {
            self.take_line(false);
        }
        self.words
    }
}

fn meaning(line: &[u8], goes_on: bool) -> Line {
    read(&String::from_utf8_lossy(line), goes_on)
}

/// Git makes two lines of `a\r\n` from the server: `remote: a\r` and
/// `remote: \n`.
fn is_empty(line: &[u8]) -> bool {
    let told = line.strip_prefix(b"remote:").unwrap_or(line);
    told.trim_ascii().is_empty()
}

/// Ends the command with everything it has started, also if nobody waits for
/// it any more, for example because the program ends.
struct Running(Option<Child>);

impl Running {
    async fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        match &mut self.0 {
            Some(child) => child.wait().await,
            None => std::future::pending().await,
        }
    }

    async fn end(&mut self) {
        let Some((mut child, mut ending)) = self.ask() else {
            return;
        };
        let mut forced = false;
        while tokio::time::timeout(LOOK, child.wait()).await.is_err() {
            if ending.is_overdue() && !forced {
                ending.force();
                let _ = child.start_kill();
                forced = true;
            }
        }
        ending.finish().await;
    }

    fn ask(&mut self) -> Option<(Child, Ending)> {
        let child = self.0.take()?;
        // `None` if it has ended and somebody has waited for it.
        let id = child.id()?;
        Some((child, Ending::ask(id, None, Signal::End)))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some((child, ending)) = self.ask() {
            ending.finish_alone(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use owo_git_domain::transfer::{Kind, Step};

    #[test]
    fn lines_come_in_pieces() {
        let transfer = Transfer::new(Kind::Push);
        let mut ear = Ear::new(Some(&transfer));
        ear.hear(b"Writing objects:  50% (1/2), 3.00 M");
        assert_eq!(transfer.state().step, Step::Waiting);
        ear.hear("iB | 1.00 MiB/s\rremote: \u{67e5}".as_bytes());
        assert_eq!(transfer.state().step, Step::Uploading);
        assert_eq!(transfer.state().bytes(), Some(3 << 20));
        ear.hear(b"\nTotal 2 (delta 0), reused 0 (delta 0)\nerror: failed");
        assert_eq!(transfer.state().step, Step::Server);
        let words = String::from_utf8(ear.words()).unwrap();
        assert_eq!(words, "remote: \u{67e5}\nerror: failed\n");
    }

    /// Written down from Git 2.56.1, with a hook on the server that was
    /// written on Windows, and one here.
    #[test]
    fn both_signs_together_end_one_line() {
        let transfer = Transfer::new(Kind::Push);
        let mut ear = Ear::new(Some(&transfer));
        ear.hear(b"remote: Errors found: 5        \rremote: \nremote: next        \rremote: \n");
        ear.hear(b"Coverage: 72% (720/1000)\r\n\r\nTests: 3\r");
        ear.hear(b"\nCompressing objects: 100% (3/3)\rCompressing objects: 100% (3/3), done.\n");
        let words = String::from_utf8(ear.words()).unwrap();
        assert_eq!(
            words,
            "remote: Errors found: 5        \nremote: next        \n\
             Coverage: 72% (720/1000)\n\nTests: 3\n"
        );
    }
}
