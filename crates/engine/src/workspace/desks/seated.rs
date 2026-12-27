//! Everybody with a place: what they did by their records, and what they do now
//! by their hooks (ADR-0060). The desks, the lamps and the list of conversations
//! start from this, so they never say different things.

use std::collections::BTreeMap;

use owo_git_domain::board::Agent;
use owo_git_domain::time::{milliseconds, seconds};
use owo_git_domain::work::desks::items::{Habits, Item, items};
use owo_git_domain::work::desks::outcome::{Outcome, Reach, outcome};
use owo_git_domain::work::desks::stays::stays;
use owo_git_domain::work::desks::{Known, Mark, OwnTask, Seat, Spell, State, follow, spells};
use owo_git_domain::work::presence::Presence;
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::{Act, What};
use serde::Serialize;

use super::around::watch_others;
use super::chief;
use crate::error::Result;
use crate::workspace::Workspace;
use crate::workspace::board::now_seconds;

pub(in crate::workspace) struct Seated<'a> {
    pub played: &'a Played,
    pub chief: Option<&'a str>,
    pub is_open: Option<bool>,
    pub spells: Vec<Spell>,
    pub items: Vec<Item>,
    /// What it does now is known from its hooks.
    pub is_live: bool,
}

/// As much of a hook as a list needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Followed {
    /// It has asked the user, and nothing has been heard of it since.
    Asks,
    Goes,
}

impl Seated<'_> {
    pub fn id(&self) -> &str {
        &self.played.actor.id
    }

    /// At rest, the records say more.
    pub fn followed(&self) -> Option<Followed> {
        let last = self.spells.last().filter(|_| self.is_live)?;
        match last.state {
            State::YourTurn => Some(Followed::Asks),
            State::Working | State::InLine => Some(Followed::Goes),
            _ => None,
        }
    }

    /// How its last turn came out, in the words of its desk.
    pub fn outcome(&self, now: i64) -> Option<Outcome> {
        let active = seconds(&self.played.actor.active_at);
        let reach = Reach {
            is_helper: self.is_helper(),
            is_open: self.is_open,
            quiet: now - active.unwrap_or(0),
        };
        outcome(&self.spells, reach)
    }

    pub fn is_helper(&self) -> bool {
        self.played.actor.helper_parent().is_some()
    }

    /// It has not come to an end yet, however long ago it began.
    pub fn is_going(&self) -> bool {
        let last = self.spells.last();
        last.is_some_and(|last| {
            matches!(last.state, State::Working | State::InLine | State::YourTurn)
        })
    }
}

impl Workspace {
    /// Everybody in the order in which they came.
    pub(in crate::workspace) fn seat<'a>(
        &self,
        id: &str,
        played: &'a [Played],
    ) -> Result<Vec<Seated<'a>>> {
        let now = now_seconds();
        let (tickets, runs) = self.line_of_work(now);
        let acts = || {
            let acts = played.iter();
            acts.flat_map(|one| one.acts.iter().map(|act| (one.actor.agent, &**act)))
        };
        let stays = stays(acts(), &tickets, &runs);
        let habits = Habits::new(acts().map(|(_, act)| act), &stays);
        let tasks = self.conversations_of_tasks(id)?.into_iter();
        // A task keeps the id with which its conversation began.
        let tasks = tasks.map(|(talk, state)| {
            let whole = played.iter().find(|one| one.is(&talk));
            (whole.map_or(talk, |one| one.actor.id.clone()), state)
        });
        let tasks: BTreeMap<String, OwnTask> = tasks.collect();
        let calls: BTreeMap<&str, &Act> = acts().filter_map(|(_, act)| called(act)).collect();
        let heard = self.settled_now(&self.project_id(id), played);

        let mut seated: Vec<Seated> = Vec::new();
        for one in played {
            let actor = &one.actor;
            let presence = presence(one, played);
            let task = own_task(one, &tasks);
            // The title of a helper is its order, and nobody goes on with a helper.
            let is_helper = actor.helper_parent().is_some();
            let mark = if is_helper {
                Mark::None
            } else {
                Mark::of(&actor.title)
            };
            let mut spells = spells(&Seat {
                played: one,
                call: calls.get(&actor.id[..]).copied(),
                presence,
                stays: &stays,
                wants_permission: task == OwnTask::Waits,
                mark,
                is_helper,
                now,
            });
            let own = heard
                .iter()
                .find(|seen| seen.who.is_at(actor.agent, &actor.id));
            let known = Known {
                latest: last_sign(one),
                presence,
                task,
                mark,
                now,
            };
            let is_live = own.is_some_and(|seen| follow(&mut spells, seen, &known));
            if is_helper {
                for spell in &mut spells {
                    spell.answer_to_chief();
                }
            }
            seated.push(Seated {
                played: one,
                chief: chief(one),
                is_open: actor.presence.is_open(actor.agent),
                spells,
                items: items(&one.acts, &stays, &habits),
                is_live,
            });
        }
        watch_others(&mut seated);
        Ok(seated)
    }
}

/// Milliseconds. Several tools can run at once: one that ends just after a
/// question about another must not make it look as if nobody waited.
const SLACK: i64 = 2_000;

/// When the records last heard from either side or saw a turn end.
fn last_sign(one: &Played) -> i64 {
    let acts = one.acts.iter().flat_map(|act| {
        let slack = match act.what {
            What::Asked { .. } => 0,
            _ => SLACK,
        };
        let times = [Some(&act.from), act.to.as_ref()].into_iter().flatten();
        times.filter_map(move |at| Some(milliseconds(at)? - slack))
    });
    let ends = one.endings.iter().map(|ending| &ending.at);
    let words = one.words.said.iter().map(|quote| &quote.at);
    let exact = ends.chain(words).filter_map(|at| milliseconds(at));
    acts.chain(exact).max().unwrap_or(0)
}

/// Whether a task of this program is at work in it. Its helpers ask in this
/// program as well, but it is not known which of them does.
fn own_task(one: &Played, tasks: &BTreeMap<String, OwnTask>) -> OwnTask {
    let helped = one.actor.helper_parent();
    match tasks.get(&one.actor.id) {
        Some(task) => *task,
        None if helped.is_some_and(|parent| tasks.contains_key(parent)) => OwnTask::Works,
        None => OwnTask::None,
    }
}

/// The call that sent a helper, by the helper.
fn called(act: &Act) -> Option<(&str, &Act)> {
    match &act.what {
        What::Started {
            whom: Some(whom),
            helper: true,
            ..
        } => Some((whom, act)),
        _ => None,
    }
}

/// A helper has no file of its own that says whether it is open. If its call is
/// not known, its conversation says at least whether it can still run.
fn presence(one: &Played, all: &[Played]) -> Presence {
    let actor = &one.actor;
    // Codex writes its helpers' activity in separate threads. Claude Code's
    // helper files get their presence from the conversation that owns them.
    let Some(talk) = one.helper_root.as_deref() else {
        return actor.presence;
    };
    if actor.agent != Agent::Claude || one.end.is_some() {
        return actor.presence;
    }
    let mut all = all.iter();
    let talk = all.find(|other| other.is(talk) && other.actor.agent == actor.agent);
    match talk.map(|talk| talk.actor.presence) {
        Some(Presence::Quiet) | None => Presence::Quiet,
        Some(_) => Presence::Recent,
    }
}
