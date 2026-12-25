//! Runs a command that has its turn, and ends it if it has to.

use std::process::ExitStatus;
use std::time::{Duration, Instant};

use owo_git_domain::queue::{End, Ticket};
use tokio::process::Command;

use super::room::Gauge;
use super::run::{Ending, NOT_RUN, Notice};
use super::signals::Signals;
use super::tree::{self, Signal};
use super::{Held, INSIDE, LOOK, Line, now};
use crate::error::{EngineError, Result};

/// The same numbers that `timeout` and `env` use for their own problems.
const TIMED_OUT: i32 = 124;
const CANNOT_RUN: i32 = 126;
const NOT_FOUND: i32 = 127;

impl Line {
    pub(super) async fn watch(
        &self,
        held: Option<&Held>,
        limit: Option<Duration>,
        mut command: Command,
        signals: &mut Signals,
        gauge: &mut Gauge,
        tell: &impl Fn(Notice),
    ) -> Result<Ending> {
        if let Some(held) = held {
            command.env(INSIDE, held.id.to_string());
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let code = match error.kind() {
                    std::io::ErrorKind::NotFound => NOT_FOUND,
                    _ => CANNOT_RUN,
                };
                tell(Notice::CannotStart(error));
                return Ok(Ending::not_run(code));
            }
        };
        let Some(id) = child.id() else {
            return Err(EngineError::code("unexpected"));
        };
        self.note(held, id);
        let begun = Instant::now();
        let mut reason: Option<(End, i32)> = None;
        let mut ending: Option<tree::Ending> = None;
        let (mut interrupted, mut forced, mut gave_way) = (false, false, false);
        let status = loop {
            tokio::select! {
                status = child.wait() => break status?,
                heard = signals.next() => {
                    interrupted = true;
                    // The command hears Ctrl+C at the terminal by itself, and
                    // decides what to do. Other signals only come here.
                    if !heard.by_all && ending.is_none() {
                        ending = Some(tree::Ending::ask(id, heard.signal));
                    }
                    continue;
                }
                () = tokio::time::sleep(LOOK) => gauge.look(),
            }
            let ticket = held.and_then(|held| self.ticket(held));
            if !gave_way && ticket.as_ref().is_some_and(|own| own.gave_way(now())) {
                gave_way = true;
                tell(Notice::GaveWay);
            }
            if let Some(ending) = &mut ending {
                if ending.is_overdue() && !forced {
                    ending.force();
                    forced = true;
                }
            } else if ticket.is_some_and(|own| own.cancelled) {
                tell(Notice::Cancelled);
                reason = Some((End::Cancelled, NOT_RUN));
                ending = Some(tree::Ending::ask(id, Signal::End));
            } else if let Some(limit) = limit.filter(|limit| begun.elapsed() > *limit) {
                tell(Notice::TimedOut(limit));
                reason = Some((End::TimedOut, TIMED_OUT));
                ending = Some(tree::Ending::ask(id, Signal::End));
            }
        };
        gauge.look();
        if let Some(ending) = ending {
            ending.finish().await;
        }
        let code = code(status);
        let (end, code) = match reason {
            Some(reason) => reason,
            None if interrupted && code != 0 => (End::Cancelled, code),
            None => (End::of(code), code),
        };
        let end = Some(end);
        Ok(Ending { code, end })
    }

    /// If this program is ended by force, the others can see that its command
    /// still runs. Without it they only start a little early.
    fn note(&self, held: Option<&Held>, id: u32) {
        let process = tree::identity(id);
        if let (Some(held), Some(process)) = (held, process) {
            let _ = self.change(|queue| {
                queue.note_process(held.id, process);
                Ok(())
            });
        }
    }

    fn ticket(&self, held: &Held) -> Option<Ticket> {
        self.read().ok()?.find(held.id).cloned()
    }
}

/// What a shell would report.
fn code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + signal;
    }
    status.code().unwrap_or(NOT_RUN)
}
