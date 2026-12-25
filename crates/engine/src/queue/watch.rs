//! Runs a command that has its turn, and ends it if it has to.

use std::process::ExitStatus;
use std::time::{Duration, Instant};

use owo_git_domain::queue::{End, Ticket};
use tokio::process::Command;

use super::awake::Awake;
use super::room::Gauge;
use super::run::{Ending, NOT_RUN, Notice};
use super::signals::Caller;
use super::{Held, INSIDE, LOOK, Line};
use crate::error::{EngineError, Result};
use crate::tree::{self, Signal};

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
        caller: &mut Caller,
        gauge: &mut Gauge,
        tell: &impl Fn(Notice),
    ) -> Result<Ending> {
        if let Some(held) = held {
            command.env(INSIDE, self.mark(held.id));
        }
        // While Git was asked something, nobody was there to hear it.
        if let Some(heard) = caller.already().await {
            return Ok(Ending::not_run(heard.code()));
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
        let mark = held.map(|held| format!("{INSIDE}={}", self.mark(held.id)));
        let ask = |signal: Signal| tree::Ending::ask(id, mark.clone(), signal);
        let mut awake = Awake::since(Instant::now());
        let mut reason: Option<(End, i32)> = None;
        // What came during the start may not have reached the command.
        let early = caller.already().await;
        let mut ending = early.map(|heard| ask(heard.signal));
        let (mut interrupted, mut forced, mut gave_way) = (early.is_some(), false, false);
        let status = loop {
            tokio::select! {
                status = child.wait() => break status?,
                heard = caller.next() => {
                    interrupted = true;
                    // The command hears Ctrl+C at the terminal by itself, and
                    // decides what to do. Other signals only come here.
                    if !heard.by_all && ending.is_none() {
                        ending = Some(ask(heard.signal));
                    }
                    continue;
                }
                () = tokio::time::sleep(LOOK) => gauge.look(),
            }
            let ran = awake.at(Instant::now());
            if let Some(held) = held.filter(|_| !gave_way && ran > self.patience.holds) {
                self.give_way(held.id);
            }
            let ticket = held.and_then(|held| self.ticket(held));
            if !gave_way && ticket.as_ref().is_some_and(|own| own.gave_way) {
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
                ending = Some(ask(Signal::End));
            } else if let Some(limit) = limit.filter(|limit| ran > *limit) {
                tell(Notice::TimedOut(limit));
                reason = Some((End::TimedOut, TIMED_OUT));
                ending = Some(ask(Signal::End));
            }
        };
        // Both can come at the same time, and then chance decides what is seen
        // first.
        interrupted |= caller.already().await.is_some();
        gauge.look();
        if let Some(ending) = ending {
            ending.finish().await;
        }
        let code = code(status);
        let (end, code) = match reason {
            Some(reason) => reason,
            // Also with 0: it has put things in order and has not finished.
            None if interrupted => (End::Cancelled, code),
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
