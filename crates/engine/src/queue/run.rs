//! Runs a command in the line, here and nowhere else.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use owo_git_domain::queue::{
    Bytes, End, Kind, Outlook, Run, Who, is_quick, passed_before, worth_repeating,
};
use tokio::process::Command;

use super::place::Work;
use super::room::{Gauge, Room};
use super::signals::Caller;
use super::wait::{Over, Waiting};
use super::{Held, Line, Request, now};
use crate::error::{EngineError, Result};

/// Set for a command that has its turn. What it starts must not wait in the
/// line again: it would wait for itself.
pub const INSIDE: &str = "OWO_GIT_AGENT_QUEUED";

/// `timeout` uses the same number for its own problems.
pub(super) const NOT_RUN: i32 = 125;

/// What the user has said about this one command.
#[derive(Debug, Clone, Copy)]
pub struct Wishes {
    /// Ends the command. Without it, the command only gives way to others
    /// after a while, and goes on.
    pub limit: Option<Duration>,
    pub reuse: Reuse,
    /// Once more, if it did not end because of the code.
    pub repeat: bool,
    /// Bytes it will write. Otherwise that is known from earlier runs.
    pub space: Option<u64>,
}

/// When a command is left out because it has already passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reuse {
    /// Only if it is certainly nothing but a check.
    Checks,
    Always,
    Never,
}

impl Reuse {
    fn allows(self, kind: Kind) -> bool {
        self == Reuse::Always || self == Reuse::Checks && kind == Kind::Check
    }
}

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
    /// It does not run, because the result is known. In seconds.
    Passed {
        ago: i64,
        took: i64,
    },
    /// So many bytes of old caches are gone.
    Cleaned(u64),
    LacksSpace {
        needs: Bytes,
        left: Bytes,
    },
    /// It has waited for space long enough, and does not run.
    NoSpaceCame,
    /// The same, but how much it needs is only an estimate. So it runs.
    TriesWithout,
    /// Another work tree of the project builds in this folder, too.
    SharesBuilds(PathBuf),
    Cancelled,
    /// It goes on, but the others no longer wait for it.
    GaveWay,
    TimedOut(Duration),
    /// The end has nothing to do with the code.
    SaysNothing {
        end: End,
        again: bool,
    },
    CannotStart(std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ending {
    /// What this program should end with.
    pub code: i32,
    /// `None` if there is no result.
    pub end: Option<End>,
}

impl Ending {
    pub(super) fn not_run(code: i32) -> Self {
        Ending { code, end: None }
    }
}

impl Line {
    /// Waits for the turn, runs the command and says how it ended. `command`
    /// says where the output goes.
    pub async fn run(
        &self,
        request: &Request,
        wishes: Wishes,
        mut caller: Caller,
        command: impl Fn() -> Command,
        tell: impl Fn(Notice),
    ) -> Result<Ending> {
        // A check is started by the service, which is never in the line.
        let inside = std::env::var(INSIDE).ok().and_then(|id| id.parse().ok());
        let inside = inside.filter(|_| request.who != Who::Check);
        if inside.is_some_and(|id| self.runs(id)) {
            tell(Notice::Inside);
            let mut gauge = Gauge::start(&Room::of(&request.folder));
            let run = self.watch(
                None,
                wishes.limit,
                command(),
                &mut caller,
                &mut gauge,
                &tell,
            );
            return run.await;
        }
        let mut may_repeat = wishes.repeat;
        loop {
            let once = self.once(request, wishes, &command, &mut caller, &tell);
            let ending = once.await?;
            let Some(end) = ending.end.filter(|end| end.says_nothing()) else {
                return Ok(ending);
            };
            let again = may_repeat && worth_repeating(end, request.kind());
            tell(Notice::SaysNothing { end, again });
            if !again {
                return Ok(ending);
            }
            may_repeat = false;
        }
    }

    async fn once(
        &self,
        request: &Request,
        wishes: Wishes,
        command: &impl Fn() -> Command,
        caller: &mut Caller,
        tell: &impl Fn(Notice),
    ) -> Result<Ending> {
        let room = Room::of(&request.folder);
        let mut gauge = Gauge::start(&room);
        let work = match self.work(request, &room, wishes.space).await {
            Ok(work) => work,
            Err(error) => {
                tell(Notice::NotQueued(&error));
                let run = self.watch(None, wishes.limit, command(), caller, &mut gauge, tell);
                return run.await;
            }
        };
        let may_reuse = wishes.reuse.allows(request.kind());
        let mut state = self.state(request).await;
        if may_reuse && let Some(ending) = known(&work.runs, &state, tell) {
            return Ok(ending);
        }
        let mut held = None;
        if !is_quick(request.kind(), work.ticket.expected) {
            match self.enter(work.ticket.clone()) {
                Ok(place) => held = Some(place),
                Err(error) => tell(Notice::NotQueued(&error)),
            }
        }
        if let Some(place) = &mut held {
            let waiting = Waiting {
                request,
                ticket: &work.ticket,
                may_reuse,
                must_fit: wishes.space.is_some(),
            };
            let waits = self.wait(place, waiting, caller, tell);
            if let Over::Ending(ending) = waits.await {
                self.give_back(held, None);
                return Ok(ending);
            }
            // Meanwhile there can be other changes, and the same command may
            // have passed for somebody else.
            state = self.state(request).await;
            let runs = self.runs_of(&work.ticket.digest);
            if may_reuse && let Some(ending) = known(&runs, &state, tell) {
                self.give_back(held, None);
                return Ok(ending);
            }
        }
        let shared = self.shares(request, &work).await;
        if let Some(folder) = &shared {
            tell(Notice::SharesBuilds(folder.clone()));
        }
        gauge = Gauge::start(&room);
        let begun = Instant::now();
        let run = self.watch(
            held.as_ref(),
            wishes.limit,
            command(),
            caller,
            &mut gauge,
            tell,
        );
        let mut ending = run.await?;
        let took = begun.elapsed().as_secs() as i64;
        let wrote = gauge.wrote();
        if ending.end == Some(End::Failed) && gauge.was_full().await {
            ending.end = Some(End::NoSpace);
        }
        let run = match ending.end {
            Some(end) => {
                // Nobody knows whose code has passed in a shared folder.
                let counts = shared.is_none() && matches!(end, End::Passed | End::Failed);
                state = state.filter(|_| counts);
                // Files that it has changed belong to the result, too.
                if state.is_some() && self.state(request).await != state {
                    state = None;
                }
                Some(remembered(work, end, took, wrote, state))
            }
            None => None,
        };
        self.give_back(held, run);
        Ok(ending)
    }

    /// If it cannot be written, the place becomes free when this program ends.
    fn give_back(&self, held: Option<Held>, run: Option<Run>) {
        if let Err(error) = self.leave(held, run.as_ref()) {
            tracing::warn!(%error, "the end of a command was not written down");
        }
    }
}

/// Whether the last run in the same state has passed. Says so, too.
pub(super) fn known(
    runs: &[Run],
    state: &Option<String>,
    tell: &impl Fn(Notice),
) -> Option<Ending> {
    let run = passed_before(runs.iter(), state.as_deref()?, now())?;
    let ago = now() - run.at - run.waited - run.took;
    let took = run.took;
    tell(Notice::Passed { ago, took });
    let end = Some(End::Passed);
    Some(Ending { code: 0, end })
}

fn remembered(work: Work, end: End, took: i64, wrote: Bytes, state: Option<String>) -> Run {
    let ticket = work.ticket;
    Run {
        at: ticket.asked_at,
        digest: ticket.digest,
        importance: ticket.importance,
        waited: (now() - ticket.asked_at - took).max(0),
        took,
        end,
        wrote: Some(wrote),
        state,
    }
}
