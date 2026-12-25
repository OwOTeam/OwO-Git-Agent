//! Waits for the turn of a command and runs it, here and nowhere else.

use std::process::ExitStatus;
use std::time::{Duration, Instant};

use owo_git_domain::queue::{End, Outlook, Run, Stop, Ticket, Turn};
use tokio::process::Command;

use super::signals::Signals;
use super::tree::{self, Signal};
use super::{Held, Line, Request, now};
use crate::error::{EngineError, Result};

/// Set for a command that has its turn. What it starts must not wait in the
/// line again: it would wait for itself.
pub const INSIDE: &str = "OWO_GIT_AGENT_QUEUED";

/// The same numbers that `timeout` and `env` use for their own problems.
const TIMED_OUT: i32 = 124;
const NOT_RUN: i32 = 125;
const CANNOT_RUN: i32 = 126;
const NOT_FOUND: i32 = 127;

const LOOK: Duration = Duration::from_millis(500);
/// The line cannot be read or written, for example because the disk is full.
/// After so long, the command runs without it.
const TROUBLE: Duration = Duration::from_secs(60);

/// What the person at the terminal should know.
#[derive(Debug)]
pub enum Notice<'a> {
    /// The command runs at once, without the line.
    NotQueued(&'a EngineError),
    /// It was asked for within a command that has its turn.
    Inside,
    Waits(&'a Outlook),
    Starts {
        waited: i64,
    },
    Stopped(Stop),
    TimedOut(Duration),
    CannotStart(std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ending {
    /// What this program should end with.
    pub code: i32,
    /// `None` if it has not run.
    pub end: Option<End>,
}

impl Ending {
    fn not_run(code: i32) -> Self {
        Ending { code, end: None }
    }
}

/// How the waiting is over.
enum Over {
    Turn,
    Ending(Ending),
}

impl Line {
    /// Waits for the turn, runs the command and says how it ended. `command`
    /// says where the output goes.
    pub async fn run(
        &self,
        request: &Request,
        limit: Option<Duration>,
        command: impl Fn() -> Command,
        tell: impl Fn(Notice),
    ) -> Result<Ending> {
        let mut signals = Signals::listen()?;
        let inside = std::env::var(INSIDE).ok().and_then(|id| id.parse().ok());
        let mut held = None;
        if inside.is_some_and(|id| self.runs(id)) {
            tell(Notice::Inside);
        } else {
            let ticket = self.ticket(request).await;
            match ticket.and_then(|ticket| Ok((self.enter(ticket.clone())?, ticket))) {
                Ok(entered) => held = Some(entered),
                Err(error) => tell(Notice::NotQueued(&error)),
            }
        }
        if let Some((place, ticket)) = &mut held
            && let Over::Ending(ending) = self.wait(place, ticket, &mut signals, &tell).await
        {
            self.give_back(held, None);
            return Ok(ending);
        }
        let begun = Instant::now();
        let place = held.as_ref().map(|(place, _)| place);
        let ending = self
            .watch(place, limit, command(), &mut signals, &tell)
            .await?;
        self.give_back(held, ending.end.map(|end| (begun.elapsed(), end)));
        Ok(ending)
    }

    async fn wait(
        &self,
        held: &mut Held,
        ticket: &Ticket,
        signals: &mut Signals,
        tell: &impl Fn(Notice),
    ) -> Over {
        let mut told = None;
        let mut trouble: Option<Instant> = None;
        loop {
            match self.visit(held) {
                Ok((Turn::Go, _)) => {
                    let waited = (now() - ticket.asked_at).max(0);
                    if told.is_some() {
                        tell(Notice::Starts { waited });
                    }
                    return Over::Turn;
                }
                Ok((Turn::Stop(stop), _)) => {
                    tell(Notice::Stopped(stop));
                    return Over::Ending(Ending::not_run(NOT_RUN));
                }
                // Somebody has deleted the file. The place is asked for again.
                Ok((Turn::Lost, _)) => match self.enter(ticket.clone()) {
                    Ok(new) => *held = new,
                    Err(error) => {
                        tell(Notice::NotQueued(&error));
                        return Over::Turn;
                    }
                },
                Ok((Turn::Wait, outlook)) => {
                    trouble = None;
                    // Not every second: agents pay for every line they read.
                    if let Some(outlook) = outlook
                        && told != Some(outlook.ahead)
                    {
                        tell(Notice::Waits(&outlook));
                        told = Some(outlook.ahead);
                    }
                }
                Err(error) => {
                    if trouble.get_or_insert_with(Instant::now).elapsed() > TROUBLE {
                        tell(Notice::NotQueued(&error));
                        return Over::Turn;
                    }
                }
            }
            tokio::select! {
                heard = signals.next() => return Over::Ending(Ending::not_run(heard.code())),
                () = tokio::time::sleep(LOOK) => {}
            }
        }
    }

    async fn watch(
        &self,
        held: Option<&Held>,
        limit: Option<Duration>,
        mut command: Command,
        signals: &mut Signals,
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
        let (mut interrupted, mut forced) = (false, false);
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
                () = tokio::time::sleep(LOOK) => {}
            }
            if let Some(ending) = &mut ending {
                if ending.is_overdue() && !forced {
                    ending.force();
                    forced = true;
                }
            } else if let Some(stop) = held.and_then(|held| self.stopped(held)) {
                tell(Notice::Stopped(stop));
                reason = Some((End::Cancelled, NOT_RUN));
                ending = Some(tree::Ending::ask(id, Signal::End));
            } else if let Some(limit) = limit.filter(|limit| begun.elapsed() > *limit) {
                tell(Notice::TimedOut(limit));
                reason = Some((End::TimedOut, TIMED_OUT));
                ending = Some(tree::Ending::ask(id, Signal::End));
            }
        };
        if let Some(ending) = ending {
            ending.finish().await;
        }
        let (code, by_system) = result(status);
        let (end, code) = match reason {
            Some(reason) => reason,
            None if status.success() => (End::Passed, code),
            None if interrupted => (End::Cancelled, code),
            None if by_system => (End::Interrupted, code),
            None => (End::Failed, code),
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

    fn stopped(&self, held: &Held) -> Option<Stop> {
        self.read().ok()?.find(held.id)?.stop
    }

    /// If it cannot be written, the place becomes free when this program ends.
    fn give_back(&self, held: Option<(Held, Ticket)>, ran: Option<(Duration, End)>) {
        let Some((held, ticket)) = held else { return };
        let run = ran.map(|(took, end)| Run {
            at: ticket.asked_at,
            digest: ticket.digest,
            importance: ticket.importance,
            waited: (now() - ticket.asked_at - took.as_secs() as i64).max(0),
            took: took.as_secs() as i64,
            end,
        });
        if let Err(error) = self.leave(held, run.as_ref()) {
            tracing::warn!(%error, "the end of a command was not written down");
        }
    }
}

/// What a shell would report, and whether the system ended the command.
fn result(status: ExitStatus) -> (i32, bool) {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return (128 + signal, true);
    }
    (status.code().unwrap_or(NOT_RUN), false)
}
