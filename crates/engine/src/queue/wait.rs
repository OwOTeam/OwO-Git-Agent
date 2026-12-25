//! Waits until a command may start: for its turn, and for enough space.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use owo_git_domain::queue::{Bytes, NOTHING_LEFT, Ticket, Turn};

use super::awake::Awake;
use super::room::Room;
use super::run::{Ending, NOT_RUN, Notice, known};
use super::signals::Caller;
use super::{Held, LOOK, Line, Request, Seen, caches, now};

/// The line cannot be read or written, for example because the disk is full.
/// After so long, the command runs without it.
const TROUBLE: Duration = Duration::from_secs(60);

/// What waits, and what is allowed for it.
#[derive(Clone, Copy)]
pub(super) struct Waiting<'a> {
    pub request: &'a Request,
    pub ticket: &'a Ticket,
    /// Whether the result of somebody else is good enough.
    pub may_reuse: bool,
    /// The user has said how much space it needs, so that is no estimate.
    pub must_fit: bool,
}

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

/// How long this program has seen others run. Each one says by itself when it
/// has run for too long, but one that is halted cannot.
#[derive(Default)]
struct Watched(HashMap<u64, Awake>);

impl Watched {
    fn too_long(&mut self, holding: &[u64], holds: Duration) -> Vec<u64> {
        let now = Instant::now();
        self.0.retain(|id, _| holding.contains(id));
        // A little later, so that it can say so by itself.
        let most = holds + LOOK * 4;
        let mut late = Vec::new();
        for id in holding {
            let awake = self.0.entry(*id).or_insert_with(|| Awake::since(now));
            if awake.at(now) > most {
                late.push(*id);
            }
        }
        late
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Line {
    pub(super) async fn wait(
        &self,
        held: &mut Held,
        waiting: Waiting<'_>,
        caller: &mut Caller,
        tell: &impl Fn(Notice),
    ) -> Over {
        let Waiting {
            request, ticket, ..
        } = waiting;
        let folder = request.folder.as_path();
        let room = Room::of(folder);
        let (mut told, mut twins) = (None, 0);
        let mut trouble: Option<Instant> = None;
        let mut lack: Option<Lack> = None;
        let mut needs = ticket.needs;
        let mut watched = Watched::default();
        let mut waited = Awake::since(Instant::now());
        let (mut cleaned, mut lacked) = (false, false);
        loop {
            let seen = self.visit(held, &mut waited);
            // Somebody who did the same has ended.
            let before = twins;
            twins = seen.as_ref().map_or(before, |seen| seen.twins);
            if let Ok(seen) = &seen {
                for id in watched.too_long(&seen.holding, self.patience.holds) {
                    self.give_way(id);
                }
            }
            if waiting.may_reuse && twins < before {
                let state = self.state(request).await;
                let runs = self.runs_of(&ticket.digest);
                if let Some(ending) = known(&runs, &state, tell) {
                    return Over::Ending(ending);
                }
            }
            match seen {
                Ok(Seen { turn: Turn::Go, .. }) => {
                    let mut left = self.lacks(held, needs, &room).await;
                    if left.is_some() && !cleaned {
                        cleaned = true;
                        let freed = caches::clean(folder).await;
                        if freed > 0 {
                            tell(Notice::Cleaned(freed));
                            left = self.lacks(held, needs, &room).await;
                        }
                    }
                    let Some(left) = left else {
                        let waited = (now() - ticket.asked_at).max(0);
                        if told.is_some() || lacked {
                            tell(Notice::Starts { waited });
                        }
                        return Over::Turn;
                    };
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
                        && told != Some((outlook.ahead, outlook.overdue))
                    {
                        tell(Notice::Waits(&outlook));
                        told = Some((outlook.ahead, outlook.overdue));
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
                && waits.looked.elapsed() > self.patience.look_for_space
            {
                let mut left = self.lacks(held, needs, &room).await;
                let alone = watched.is_empty() && !waiting.must_fit;
                let patience = match alone {
                    true => self.patience.space_alone,
                    false => self.patience.space,
                };
                if let Some(left_now) = left
                    && waits.since.elapsed() > patience
                {
                    // An estimate can be wrong, and then nothing would ever run
                    // here again. On a full disk, nothing works anyway.
                    if waiting.must_fit || !Bytes::both(NOTHING_LEFT).fits(left_now) {
                        tell(Notice::NoSpaceCame);
                        return Over::Ending(Ending::not_run(NOT_RUN));
                    }
                    tell(Notice::TriesWithout);
                    needs = Bytes::default();
                    left = None;
                }
                waits.looked = Instant::now();
                if left.is_none() {
                    self.step_back(held, false);
                    lack = None;
                }
            }
            tokio::select! {
                heard = caller.next() => return Over::Ending(Ending::not_run(heard.code())),
                () = tokio::time::sleep(LOOK) => {}
            }
        }
    }

    /// What is left, if that is too little for it and for those that already
    /// run.
    async fn lacks(&self, held: &Held, needs: Bytes, room: &Room) -> Option<Bytes> {
        // Whoever says that it needs nothing does not want to be asked.
        if needs == Bytes::default() {
            return None;
        }
        let queue = self.read().unwrap_or_default();
        let needs = needs.plus(queue.claimed(held.id));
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
