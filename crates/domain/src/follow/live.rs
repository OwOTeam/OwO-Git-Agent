//! From messages to states. Hooks run beside the agent, so a message can come
//! too late, twice, or never. Each rule here is about one of these.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Arc;

use serde::Serialize;

use super::{CLOCK, Deed, Happened, Reason, Step, Who};
use crate::board::Agent;
use crate::time::seconds;
use crate::work::{Act, What};

/// Milliseconds. A step that began so shortly after the end of a turn belongs
/// to that turn: no model answers faster.
const SETTLES: i64 = 500;
/// Milliseconds. Many permissions are given at once, by the user or by a rule.
/// Claude Code waits as long before it calls the user (2026-12-25).
pub const PATIENCE: i64 = 6_000;
/// Milliseconds. As at the desks: without a sign for so long, in the middle of
/// a turn and with nothing at work, nobody can say any more that it goes on.
const LOST: i64 = 600_000;
/// Milliseconds. What is older is only in the records.
const KEPT: i64 = 24 * 3_600_000;
/// Seconds. The records round down, and two clocks are read one after the other.
const SLACK: i64 = 2;
const MOST_ACTORS: usize = 500;
const MOST_STEPS: usize = 64;

/// Everybody who was heard of, only in memory.
#[derive(Debug, Default)]
pub struct Live {
    actors: HashMap<Who, Actor>,
}

#[derive(Debug)]
struct Actor {
    /// Id of the project.
    project: String,
    folder: String,
    heard: i64,
    turn: Turn,
    since: i64,
    /// The last time somebody wanted something, also in the middle of a turn.
    asked: i64,
    steps: BTreeMap<String, Running>,
    /// Steps whose end came before their beginning.
    over: VecDeque<String>,
    /// A permission that is wanted for a step nobody knows yet.
    early: Option<(Deed, i64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Works,
    Rests { background: usize },
    Stopped,
    Broke { why: Reason },
    Left,
}

#[derive(Debug)]
struct Running {
    deed: Deed,
    from: i64,
    /// Since when it waits for the user.
    asks: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Now {
    /// Nothing is at work, so the model is.
    Thinks,
    Does {
        deed: Deed,
    },
    /// It asked the user, and nothing has been heard of this step since. The
    /// user may have answered: agents do not say so.
    Asks {
        deed: Deed,
    },
    Rests {
        background: usize,
    },
    Stopped,
    Broke {
        why: Reason,
    },
    /// No sign for a long time.
    Unclear,
}

/// One of them at this moment. Times are seconds since 1970, as at the desks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    #[serde(flatten)]
    pub who: Who,
    pub folder: String,
    pub now: Now,
    pub since: i64,
    /// The last sign of any kind.
    pub heard: i64,
    /// For ordering against the record, even within the same second.
    #[serde(skip)]
    pub heard_ms: i64,
}

impl Live {
    /// `project` is where the folder of the step belongs.
    pub fn take(&mut self, project: &str, step: Step) {
        let Step {
            who,
            at,
            folder,
            what,
        } = step;
        if what == Happened::Stopped || what == Happened::Left {
            self.end_helpers(&who, &what, at);
        }
        // The clock was set back. Everything new would look too old until the
        // time from before is reached again.
        if self
            .actors
            .get(&who)
            .is_some_and(|actor| actor.heard - at > CLOCK)
        {
            self.actors.remove(&who);
        }
        if !self.actors.contains_key(&who) {
            self.make_room(at);
        }
        let actor = self.actors.entry(who).or_insert_with(|| Actor {
            project: project.to_owned(),
            folder: folder.clone(),
            heard: at,
            turn: Turn::Rests { background: 0 },
            // So that the first message is never too old.
            since: i64::MIN / 2,
            asked: i64::MIN / 2,
            steps: BTreeMap::new(),
            over: VecDeque::new(),
            early: None,
        });
        actor.heard = actor.heard.max(at);
        project.clone_into(&mut actor.project);
        actor.folder = folder;
        actor.take(what, at);
    }

    /// Those that worked for a conversation do not go on without it. Whoever
    /// does will be heard of again.
    fn end_helpers(&mut self, chief: &Who, what: &Happened, at: i64) {
        let is_own =
            |who: &Who| who.helper.is_some() && who.agent == chief.agent && who.talk == chief.talk;
        let own = self.actors.iter_mut().filter(|(who, _)| is_own(who));
        for (_, helper) in own.filter(|_| chief.helper.is_none()) {
            if helper.turn == Turn::Works || *what == Happened::Left {
                helper.take(what.clone(), at);
            }
        }
    }

    fn make_room(&mut self, now: i64) {
        self.actors.retain(|_, actor| now - actor.heard < KEPT);
        if self.actors.len() >= MOST_ACTORS {
            let oldest = self.actors.iter().min_by_key(|(_, actor)| actor.heard);
            if let Some(who) = oldest.map(|(who, _)| who.clone()) {
                self.actors.remove(&who);
            }
        }
    }

    /// The user does not want this project to be followed any more.
    pub fn forget(&mut self, project: &str) {
        self.actors.retain(|_, actor| actor.project != project);
    }

    /// Its hook is gone, so nothing would ever end what it does now.
    pub fn forget_agent(&mut self, agent: Agent) {
        self.actors.retain(|who, _| who.agent != agent);
    }

    /// The user says that a question was answered. `since` is the one that was
    /// shown, in seconds. A later one still waits, and so does the same step if
    /// it asks again. Returns whether there was such a question.
    pub fn answered(&mut self, project: &str, who: &Who, since: i64) -> bool {
        let actor = self.actors.get_mut(who);
        let Some(actor) = actor.filter(|actor| actor.project == project) else {
            return false;
        };
        let was_shown = |asked: &mut i64| *asked / 1000 <= since;
        let steps = actor.steps.values_mut();
        let answered = steps.filter_map(|step| step.asks.take_if(was_shown));
        let early = actor.early.take_if(|(_, asked)| was_shown(asked));
        answered.count() + usize::from(early.is_some()) > 0
    }

    /// The records know the end of some steps that no hook has told. A message
    /// can be lost, and Codex says nothing after a step that failed or was
    /// refused (2026-12-25). Both name a step in the same way.
    pub fn settle(&mut self, who: &Who, acts: &[Arc<Act>]) {
        let Some(actor) = self.actors.get_mut(who) else {
            return;
        };
        let is_over = |id: &str| {
            let mut own = acts.iter().rev().filter(|act| act.id == id);
            own.any(|act| act.to.is_some())
        };
        actor.steps.retain(|id, _| !is_over(id));
        // A question about a step that nobody knows ends with the next one.
        let is_step = |act: &&Arc<Act>| !matches!(act.what, What::Answered { .. });
        let steps = acts.iter().filter(is_step);
        let begun = steps.filter_map(|act| seconds(&act.from)).max();
        let is_past = |asked: i64| begun.is_some_and(|begun| begun > asked / 1000 + SLACK);
        actor.early.take_if(|(_, asked)| is_past(*asked));
    }

    /// Where somebody was heard of.
    pub fn projects(&self) -> BTreeSet<&str> {
        self.actors
            .values()
            .map(|actor| &actor.project[..])
            .collect()
    }

    /// Where a turn goes on, or cannot go on until a plan is there again.
    /// Everywhere else nothing changes until somebody is heard of again.
    pub fn unfinished(&self, now: i64) -> BTreeSet<&str> {
        let is_over = |actor: &Actor| match actor.state(now).0 {
            Now::Thinks | Now::Does { .. } | Now::Asks { .. } => false,
            Now::Rests { background } => background == 0,
            Now::Broke { why } => why != Reason::Limit,
            Now::Stopped | Now::Unclear => true,
        };
        let going = self.actors.values();
        let going = going.filter(|actor| actor.is_recent(now) && !is_over(actor));
        going.map(|actor| &actor.project[..]).collect()
    }

    /// Everybody in a project. `now` is in milliseconds.
    pub fn seen(&self, project: &str, now: i64) -> Vec<Seen> {
        let here = self.actors.iter().filter(|(_, actor)| {
            actor.project == project && actor.turn != Turn::Left && actor.is_recent(now)
        });
        let mut seen: Vec<Seen> = here
            .map(|(who, actor)| {
                let (state, since) = actor.state(now);
                Seen {
                    who: who.clone(),
                    folder: actor.folder.clone(),
                    now: state,
                    since: since / 1000,
                    heard: actor.heard / 1000,
                    heard_ms: actor.heard,
                }
            })
            .collect();
        seen.sort_by(|a, b| (&a.who.talk, &a.who.helper).cmp(&(&b.who.talk, &b.who.helper)));
        seen
    }
}

impl Actor {
    fn is_recent(&self, now: i64) -> bool {
        now - self.heard < KEPT && self.heard - now <= CLOCK
    }

    fn take(&mut self, what: Happened, at: i64) {
        match what {
            Happened::Asked | Happened::HelperBegan => {
                self.asked = self.asked.max(at);
                if at >= self.since && self.turn != Turn::Works {
                    self.turn_to(Turn::Works, at);
                }
            }
            Happened::Began { id, deed } => {
                if let Some(place) = self.over.iter().position(|over| *over == id) {
                    self.over.remove(place);
                } else if self.goes_on(at) {
                    let early = self.early.take_if(|(wanted, _)| *wanted == deed);
                    let asks = early.map(|(_, since)| since);
                    let asks = asks.or(deed.is_question().then_some(at));
                    let from = at;
                    self.add(id, Running { deed, from, asks });
                }
            }
            Happened::Ended { id } => {
                self.early = None;
                if self.steps.remove(&id).is_none() {
                    if self.over.len() == MOST_STEPS {
                        self.over.pop_front();
                    }
                    self.over.push_back(id);
                }
            }
            Happened::Wants { deed } => {
                if self.goes_on(at) {
                    let same = self.steps.values_mut().filter(|step| step.deed == deed);
                    match same.max_by_key(|step| step.from) {
                        Some(step) => step.asks = step.asks.or(Some(at)),
                        None => self.early = Some((deed, at)),
                    }
                }
            }
            Happened::HelperEnded => self.rest(Turn::Rests { background: 0 }, at),
            Happened::Rested { background } => self.rest(Turn::Rests { background }, at),
            Happened::Stopped => self.rest(Turn::Stopped, at),
            Happened::Broke { why } => self.rest(Turn::Broke { why }, at),
            Happened::Left => self.rest(Turn::Left, at),
        }
    }

    /// Whether a step at this moment belongs to a turn. If none is known, one
    /// begins with it: something in the background can wake an agent up.
    fn goes_on(&mut self, at: i64) -> bool {
        if self.turn == Turn::Works {
            return true;
        }
        let is_new = at >= self.since + SETTLES;
        if is_new {
            self.turn_to(Turn::Works, at);
        }
        is_new
    }

    fn rest(&mut self, turn: Turn, at: i64) {
        // The end of the turn before, which was overtaken by the next one.
        if at >= self.since.max(self.asked) {
            self.turn_to(turn, at);
        }
    }

    /// No step outlives its turn. What goes on in the background has its own
    /// end, and only the records know it.
    fn turn_to(&mut self, turn: Turn, at: i64) {
        self.turn = turn;
        self.since = at;
        self.steps.clear();
        self.early = None;
    }

    fn add(&mut self, id: String, step: Running) {
        if self.steps.len() >= MOST_STEPS {
            let oldest = self.steps.iter().min_by_key(|(_, step)| step.from);
            if let Some(id) = oldest.map(|(id, _)| id.clone()) {
                self.steps.remove(&id);
            }
        }
        self.steps.insert(id, step);
    }

    fn state(&self, now: i64) -> (Now, i64) {
        match self.turn {
            Turn::Works => self.work(now),
            Turn::Rests { background } => (Now::Rests { background }, self.since),
            Turn::Broke { why } => (Now::Broke { why }, self.since),
            Turn::Stopped | Turn::Left => (Now::Stopped, self.since),
        }
    }

    fn work(&self, now: i64) -> (Now, i64) {
        let known = self.steps.values();
        let asking = known.filter_map(|step| Some((&step.deed, step.asks?)));
        let early = self.early.iter().map(|(deed, since)| (deed, *since));
        let is_waiting =
            |(deed, since): &(&Deed, i64)| deed.is_question() || now - since >= PATIENCE;
        // Whoever has waited longest comes first.
        let asking = asking.chain(early).filter(is_waiting);
        if let Some((deed, since)) = asking.min_by_key(|(_, since)| *since) {
            return (Now::Asks { deed: deed.clone() }, since);
        }
        if let Some(step) = self.steps.values().max_by_key(|step| step.from) {
            let deed = step.deed.clone();
            return (Now::Does { deed }, step.from);
        }
        if now - self.heard >= LOST {
            return (Now::Unclear, self.heard);
        }
        (Now::Thinks, self.heard)
    }
}
