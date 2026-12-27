//! Invented records, and what the desks make of them.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::events::{Kind, turned};
use super::items::{Habits, items};
use super::needs::{Wish, needs};
use super::stays::{Stay, stays};
use super::*;
use crate::board::Agent;
use crate::board::trash::Cause;
use crate::queue::{self, Importance, Run};
use crate::time::{rfc3339, seconds};
use crate::work::record::{Closing, Ending};
use crate::work::{Act, Actor, End, What};

const START: &str = "2026-12-25T10:00:00Z";

/// So many seconds after the start.
fn at(second: i64) -> i64 {
    seconds(START).unwrap() + second
}

fn act(id: &str, from: i64, to: Option<i64>, end: End, what: What) -> Act {
    Act {
        id: id.to_owned(),
        actor: "a".into(),
        from: rfc3339(at(from)),
        to: to.map(|to| rfc3339(at(to))),
        what,
        end,
        spent: None,
    }
}

fn asked(second: i64) -> Act {
    let what = What::Asked { by: None };
    act(&format!("q{second}"), second, Some(second), End::Done, what)
}

fn edited(second: i64) -> Act {
    let what = What::Edited {
        folder: Some("/p".to_owned()),
        path: "a.rs".to_owned(),
    };
    act(&format!("e{second}"), second, Some(second), End::Done, what)
}

fn ran(id: &str, from: i64, to: Option<i64>, end: End, background: bool) -> Act {
    let what = What::ran("Test it", "owo-git-agent queue -- cargo test", background);
    act(id, from, to, end, what)
}

fn planned(second: i64, done: usize, step: Option<&str>) -> Act {
    let step = step.map(str::to_owned);
    let what = What::Planned { done, all: 3, step };
    act(&format!("p{second}"), second, Some(second), End::Done, what)
}

fn ended(second: i64, how: Closing) -> Ending {
    let at = rfc3339(at(second));
    Ending { at, how }
}

fn said(second: i64) -> Ending {
    ended(second, Closing::Said { question: None })
}

/// What it looks like after an hour, or after `now` seconds.
struct Scene {
    played: Played,
    presence: Presence,
    stays: BTreeMap<String, Stay>,
    now: i64,
    mark: Mark,
    permission: bool,
    is_helper: bool,
    /// What sent it, if it is a helper.
    call: Option<Act>,
}

impl Scene {
    fn new(presence: Presence, acts: Vec<Act>, endings: Vec<Ending>) -> Self {
        let last = acts.last().map(|act| act.from.clone()).unwrap_or_default();
        let actor = Actor {
            agent: Agent::Claude,
            id: "a".to_owned(),
            title: "a".to_owned(),
            model: None,
            folder: "/p".to_owned(),
            branch: None,
            parent: None,
            presence,
            began_at: START.to_owned(),
            active_at: last,
        };
        let played = Played {
            actor,
            before: Vec::new(),
            acts: acts.into_iter().map(Arc::new).collect(),
            step: None,
            end: None,
            helper_root: None,
            endings,
            full: Default::default(),
            unsaid: false,
            words: Arc::default(),
            copied_until: String::new(),
        };
        Scene {
            played,
            presence,
            stays: BTreeMap::new(),
            now: 3600,
            mark: Mark::None,
            permission: false,
            is_helper: false,
            call: None,
        }
    }

    fn at(self, now: i64) -> Self {
        Scene { now, ..self }
    }

    fn spells(&self) -> Vec<Spell> {
        spells(&Seat {
            played: &self.played,
            call: self.call.as_ref(),
            presence: self.presence,
            stays: &self.stays,
            wants_permission: self.permission,
            mark: self.mark,
            is_helper: self.is_helper,
            now: at(self.now),
        })
    }

    fn last(&self) -> (State, Doing) {
        let last = self.spells().pop().unwrap();
        assert_eq!(last.to, None);
        (last.state, last.doing)
    }
}

/// When each stretch begins, in seconds after the start, and its state.
fn states(spells: &[Spell]) -> Vec<(i64, State)> {
    for pair in spells.windows(2) {
        assert_eq!(pair[0].to, Some(pair[1].from), "a gap in {spells:?}");
    }
    let states = spells.iter().map(|one| (one.from - at(0), one.state));
    states.collect()
}

fn waits() -> Doing {
    Doing::WaitsFor {
        note: "Test it".to_owned(),
        category: Some(Category::Test),
        count: 1,
    }
}

fn broke(why: Why, what: &str) -> (State, Doing) {
    let what = what.to_owned();
    (State::Failed, Doing::Broke { why, what })
}

mod around;
mod marks;
mod now;
mod outcome;
mod question;
mod table;
