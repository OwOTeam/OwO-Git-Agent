//! Waits until a command may start: for its turn, and for enough space.

use std::time::{Duration, Instant};

use owo_git_domain::queue::{Bytes, Ticket, Turn};

use super::room::Room;
use super::run::{Ending, NOT_RUN, Notice, known};
use super::signals::Signals;
use super::{Held, LOOK, Line, Request, Seen, caches, now};

/// The line cannot be read or written, for example because the disk is full.
/// After so long, the command runs without it.
const TROUBLE: Duration = Duration::from_secs(60);
/// Looking for space can mean to look at very many files.
const LOOK_FOR_SPACE: Duration = Duration::from_secs(20);
/// By then, somebody has to do something about it.
const NO_SPACE: Duration = Duration::from_secs(30 * 60);

/// How the waiting is over.
pub(super) enum Over {
    Turn,
    Ending(Ending),
}

/// Since when a command waits for space, and when it last looked.
struct Lack {
    since: Instant,
    looked: Instant,
}

impl Line {
    pub(super) async fn wait(
        &self,
        held: &mut Held,
        ticket: &Ticket,
        request: &Request,
        may_reuse: bool,
        signals: &mut Signals,
        tell: &impl Fn(Notice),
    ) -> Over {
        let folder = request.folder.as_path();
        let room = Room::of(folder);
        let (mut told, mut twins) = (None, 0);
        let mut trouble: Option<Instant> = None;
        let mut lack: Option<Lack> = None;
        let (mut cleaned, mut lacked) = (false, false);
        loop {
            let seen = self.visit(held);
            // Somebody who did the same has ended.
            let before = twins;
            twins = seen.as_ref().map_or(before, |seen| seen.twins);
            if may_reuse && twins < before {
                let state = self.state(request).await;
                let runs = self.runs_of(&ticket.digest);
                if let Some(ending) = known(&runs, &state, tell) {
                    return Over::Ending(ending);
                }
            }
            match seen {
                Ok(Seen { turn: Turn::Go, .. }) => {
                    let mut left = self.lacks(held, ticket, &room).await;
                    if left.is_some() && !cleaned {
                        cleaned = true;
                        let freed = caches::clean(folder).await;
                        if freed > 0 {
                            tell(Notice::Cleaned(freed));
                            left = self.lacks(held, ticket, &room).await;
                        }
                    }
                    let Some(left) = left else {
                        let waited = (now() - ticket.asked_at).max(0);
                        if told.is_some() || lacked {
                            tell(Notice::Starts { waited });
                        }
                        return Over::Turn;
                    };
                    let needs = ticket.needs;
                    tell(Notice::LacksSpace { needs, left });
                    self.step_back(held, true);
                    lacked = true;
                    let looked = Instant::now();
                    lack = Some(Lack {
                        since: looked,
                        looked,
                    });
                }
                Ok(Seen {
                    turn: Turn::Cancelled,
                    ..
                }) => {
                    tell(Notice::Cancelled);
                    return Over::Ending(Ending::not_run(NOT_RUN));
                }
                // Somebody has deleted the file. The place is asked for again.
                Ok(Seen {
                    turn: Turn::Lost, ..
                }) => match self.enter(ticket.clone()) {
                    Ok(new) => *held = new,
                    Err(error) => {
                        tell(Notice::NotQueued(&error));
                        return Over::Turn;
                    }
                },
                Ok(Seen { outlook, .. }) => {
                    trouble = None;
                    // Not every second: agents pay for every line they read.
                    if let Some(outlook) = outlook
                        && lack.is_none()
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
            if let Some(waits) = &mut lack
                && waits.looked.elapsed() > LOOK_FOR_SPACE
            {
                if waits.since.elapsed() > NO_SPACE {
                    tell(Notice::NoSpaceCame);
                    return Over::Ending(Ending::not_run(NOT_RUN));
                }
                waits.looked = Instant::now();
                if self.lacks(held, ticket, &room).await.is_none() {
                    self.step_back(held, false);
                    lack = None;
                }
            }
            tokio::select! {
                heard = signals.next() => return Over::Ending(Ending::not_run(heard.code())),
                () = tokio::time::sleep(LOOK) => {}
            }
        }
    }

    /// What is left, if that is too little for it and for those that already
    /// run.
    async fn lacks(&self, held: &Held, ticket: &Ticket, room: &Room) -> Option<Bytes> {
        // Whoever says that it needs nothing does not want to be asked.
        if ticket.needs == Bytes::default() {
            return None;
        }
        let queue = self.read().unwrap_or_default();
        let needs = ticket.needs.plus(queue.claimed(held.id));
        if needs.fits(room.at_least()) {
            return None;
        }
        let left = room.exactly().await;
        (!needs.fits(left)).then_some(left)
    }

    /// Others may go first until there is space again. If this cannot be
    /// written, they only wait a little longer.
    fn step_back(&self, held: &Held, lacks: bool) {
        let _ = self.change(|queue| {
            match lacks {
                true => queue.step_back(held.id),
                false => queue.has_space(held.id),
            }
            Ok(())
        });
    }
}
