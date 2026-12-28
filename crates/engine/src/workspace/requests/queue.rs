//! The requests that wait, and who hears of a change. Whatever comes first, an
//! answer, the end of the time or the end of the agent, counts, and that is
//! decided under one lock.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use owo_git_domain::visits::Visitor;
use tokio::sync::{OnceCell, oneshot, watch};
use tokio::time::{Instant, timeout_at};

use super::super::board::now_seconds;
use super::super::lock;
use super::super::proposals::Seen;
use super::reads::Reads;
use super::{RequestView, Workspace};
use crate::error::{EngineError, Result};

/// More questions than this at once are no help to anybody.
const MOST_OPEN: usize = 5;
/// Of lines that a hook holds. Behind each of them, an agent stands still.
const MOST_HELD: usize = 30;
const MOST_AGREED: usize = 50;
const LOOK_AT_THE_CLOCK: Duration = Duration::from_secs(2);
/// A window that can be seen asks every few seconds.
pub(super) const AROUND: Duration = Duration::from_secs(8);
pub(in crate::workspace) struct Requests {
    pub(super) reads: Mutex<Reads>,
    pub(super) open: Mutex<Vec<Open>>,
    /// Goes up with every change, for windows that wait for one.
    pub(super) news: watch::Sender<u64>,
    /// When a window last asked.
    pub(super) looked: Mutex<Option<Instant>>,
    /// The last ones that were agreed to, for a window that was too late.
    agreed: Mutex<VecDeque<String>>,
    /// The service ends.
    is_closed: watch::Sender<bool>,
}

impl Default for Requests {
    fn default() -> Self {
        Requests {
            reads: Mutex::default(),
            open: Mutex::default(),
            news: watch::Sender::new(1),
            looked: Mutex::default(),
            agreed: Mutex::default(),
            is_closed: watch::Sender::new(false),
        }
    }
}

/// The clock of the program stands still while the computer sleeps, but the
/// agent and the user do not count like that. So the one on the wall counts,
/// too, and whichever is there first.
#[derive(Debug, Clone, Copy)]
pub(in crate::workspace) struct Deadline {
    running: Instant,
    /// Seconds since 1970.
    pub wall: i64,
}

/// One clock per tool call. Looking up the client timeout may run its CLI,
/// so only do it if a question is actually needed.
pub(in crate::workspace) struct ToolTime {
    start: Deadline,
    end: OnceCell<Deadline>,
}

impl ToolTime {
    pub fn new() -> Self {
        Self {
            start: Deadline::after(0),
            end: OnceCell::new(),
        }
    }

    /// A copy must not even start the caller's CLI to look up its timeout
    /// before consent. Keep 180 seconds for the reply, within the 590 s cap.
    pub fn asking() -> (Self, Deadline) {
        let clock = Self::new();
        let limit = |seconds: u64| Deadline {
            running: clock.start.running + Duration::from_secs(seconds),
            wall: clock.start.wall + seconds as i64,
        };
        let end = limit(590);
        let _ = clock.end.set(limit(410));
        (clock, end)
    }

    pub async fn deadline(&self, workspace: &Workspace, visitor: &Visitor) -> Deadline {
        *self
            .end
            .get_or_init(|| async {
                let seconds = workspace.patience_with(visitor).await;
                Deadline {
                    running: self.start.running + Duration::from_secs(seconds),
                    wall: self.start.wall + seconds as i64,
                }
            })
            .await
    }
}

impl Deadline {
    pub async fn elapsed(self) {
        while !self.is_over() {
            tokio::time::sleep_until(self.next()).await;
        }
    }

    pub fn earlier(self, other: Self) -> Self {
        Self {
            running: self.running.min(other.running),
            wall: self.wall.min(other.wall),
        }
    }

    pub fn after(seconds: u64) -> Self {
        Deadline {
            running: Instant::now() + Duration::from_secs(seconds),
            wall: now_seconds() + seconds as i64,
        }
    }

    pub fn is_over(&self) -> bool {
        self.running <= Instant::now() || self.wall <= now_seconds()
    }

    /// Both kinds of question use the same clocks. Expiry takes the sender
    /// under the queue lock, unless somebody answered at the last moment.
    pub async fn wait<T>(
        self,
        mut answer: oneshot::Receiver<T>,
        expire: impl FnOnce(),
    ) -> Option<T> {
        while !self.is_over() {
            if let Ok(decision) = timeout_at(self.next(), &mut answer).await {
                return decision.ok();
            }
        }
        expire();
        answer.await.ok()
    }

    /// When to look again whether it is over.
    fn next(&self) -> Instant {
        self.running.min(Instant::now() + LOOK_AT_THE_CLOCK)
    }
}

pub(super) struct Open {
    pub view: RequestView,
    connection: String,
    pub ends: Deadline,
    /// `None` while it is prepared, and after an answer.
    pub answer: Option<oneshot::Sender<Decision>>,
}

pub(super) enum Decision {
    Agree,
    No { reason: String, never: bool },
    Withdrawn,
}

impl Requests {
    pub(super) fn change<T>(&self, change: impl FnOnce(&mut Vec<Open>) -> T) -> T {
        let result = change(&mut lock(&self.open));
        self.news.send_modify(|version| *version += 1);
        result
    }

    /// Only one of an agent, and not too many together. Lines that are held can
    /// come from several helpers of one agent.
    pub(super) fn insert(
        &self,
        view: RequestView,
        connection: &str,
        ends: Deadline,
    ) -> Result<Waiting<'_>> {
        let id = view.id.clone();
        self.change(|open| {
            let same = open.iter().filter(|other| other.view.held == view.held);
            let (count, own) = same.fold((0, false), |(count, own), other| {
                (count + 1, own || other.connection == connection)
            });
            let is_full = match view.held {
                true => count >= MOST_HELD,
                false => count >= MOST_OPEN || own,
            };
            if is_full {
                return Err(EngineError::code("too_many_requests"));
            }
            open.push(Open {
                view,
                connection: connection.to_owned(),
                ends,
                answer: None,
            });
            Ok(())
        })?;
        Ok(Waiting {
            requests: self,
            id,
            ends,
        })
    }

    pub(in crate::workspace) fn holds_a_line(&self) -> bool {
        lock(&self.open).iter().any(|request| request.view.held)
    }

    pub(super) fn is_closed(&self) -> bool {
        *self.is_closed.borrow()
    }

    /// Comes back as soon as the service ends.
    pub(super) async fn closed(&self) {
        let mut closed = self.is_closed.subscribe();
        // It fails only if nobody can close it any more.
        let _ = closed.wait_for(|closed| *closed).await;
    }

    pub(super) fn close(&self) {
        self.is_closed.send_replace(true);
        self.withdraw_reads("cancelled");
        self.withdraw(|_| true);
    }

    pub(super) fn note_agreed(&self, id: &str) {
        let mut agreed = lock(&self.agreed);
        agreed.truncate(MOST_AGREED - 1);
        agreed.push_front(id.to_owned());
    }

    /// Why nobody can decide about this one any more.
    pub(super) fn over(&self, id: &str) -> EngineError {
        let agreed = lock(&self.agreed).iter().any(|known| known == id);
        EngineError::code(if agreed {
            "request_agreed"
        } else {
            "request_over"
        })
    }

    /// Whether a window will show a new request.
    pub(super) fn is_watched(&self) -> bool {
        let looked = lock(&self.looked).is_some_and(|at| at.elapsed() < AROUND);
        looked || self.news.receiver_count() > 0
    }

    /// Agents get nothing from this program any more. What they run themselves
    /// still waits.
    pub(in crate::workspace) fn withdraw_requests(&self) {
        self.withdraw_reads("agents_paused");
        self.withdraw(|view| !view.held);
    }

    /// Nobody can agree to these any more.
    fn withdraw(&self, which: impl Fn(&RequestView) -> bool) {
        self.change(|open| {
            for request in open.iter_mut().filter(|open| which(&open.view)) {
                if let Some(answer) = request.answer.take() {
                    let _ = answer.send(Decision::Withdrawn);
                }
            }
        });
    }
}

/// One request. It is gone as soon as nobody waits for it any more.
pub(super) struct Waiting<'a> {
    requests: &'a Requests,
    pub id: String,
    pub ends: Deadline,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let gone = |open: &mut Vec<Open>| open.retain(|request| request.view.id != self.id);
        self.requests.change(gone);
    }
}

impl Waiting<'_> {
    /// `None` if nobody answered in time.
    pub async fn ask(&self, seen: &[Seen], changed: bool) -> Option<Decision> {
        let (sender, answer) = oneshot::channel();
        self.requests.change(|open| {
            let request = open.iter_mut().find(|request| request.view.id == self.id)?;
            request.answer = Some(sender);
            let (first, others) = seen.split_first()?;
            request.view.rehearsal.clone_from(&first.rehearsal);
            request.view.trouble.clone_from(&first.trouble);
            request.view.unseen.clone_from(&first.unseen);
            request.view.branch.clone_from(&first.branch);
            for (part, seen) in request.view.also.iter_mut().zip(others) {
                part.rehearsal.clone_from(&seen.rehearsal);
                part.trouble.clone_from(&seen.trouble);
                part.unseen.clone_from(&seen.unseen);
                part.branch.clone_from(&seen.branch);
            }
            request.view.round += 1;
            request.view.changed = changed;
            request.view.working = false;
            Some(())
        });
        self.ends
            .wait(answer, || {
                self.requests.change(|open| {
                    let request = open.iter_mut().find(|request| request.view.id == self.id);
                    request.and_then(|request| request.answer.take());
                });
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn time_goes_on_while_the_computer_sleeps() {
        assert!(!Deadline::after(60).is_over());
        assert!(Deadline::after(0).is_over());
        // The clock of the program has not moved, but the one on the wall has.
        let slept = Deadline {
            wall: now_seconds() - 1,
            ..Deadline::after(600)
        };
        assert!(slept.is_over());
        assert!(slept.next() <= Instant::now() + LOOK_AT_THE_CLOCK);
    }
}
