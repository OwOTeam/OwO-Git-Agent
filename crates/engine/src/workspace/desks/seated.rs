//! Everybody with a place: what they did by their records, and what they do now
//! by their hooks (ADR-0060). The desks and the lamps start from this.

use std::collections::BTreeMap;

use owo_git_domain::board::{Stage, title};
use owo_git_domain::time::seconds;
use owo_git_domain::work::desks::items::{Habits, Item, items};
use owo_git_domain::work::desks::stays::stays;
use owo_git_domain::work::desks::{Seat, Spell, State, follow, spells};
use owo_git_domain::work::presence::Presence;
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::{Act, What};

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

impl Seated<'_> {
    pub fn id(&self) -> &str {
        &self.played.actor.id
    }

    pub fn is_helper(&self) -> bool {
        self.id().contains(':')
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
    pub(in crate::workspace) fn seat<'a>(
        &self,
        id: &str,
        played: &'a [Played],
    ) -> Result<Vec<Seated<'a>>> {
        let now = now_seconds();
        let (tickets, runs) = self.line_of_work(now);
        let acts = || {
            let acts = played.iter();
            acts.flat_map(|one| one.acts.iter().map(|act| (one.actor.agent, act)))
        };
        let stays = stays(acts(), &tickets, &runs);
        let habits = Habits::new(acts().map(|(_, act)| act), &stays);
        let asking = self.asking_conversations(id)?;
        let calls: BTreeMap<&str, &Act> = acts().filter_map(|(_, act)| called(act)).collect();
        let heard = self.followed_now(&self.project_id(id));

        let mut seated: Vec<Seated> = Vec::new();
        for one in played {
            let actor = &one.actor;
            let presence = presence(one, played);
            let mut spells = spells(&Seat {
                played: one,
                call: calls.get(&actor.id[..]).copied(),
                presence,
                stays: &stays,
                wants_permission: asking.contains(&actor.id),
                is_marked_done: is_marked_done(&actor.title),
                now,
            });
            let own = heard
                .iter()
                .find(|seen| seen.who.is_at(actor.agent, &actor.id));
            let is_live =
                own.is_some_and(|seen| follow(&mut spells, seen, last_sign(one), presence, now));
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

/// When it did something last, or came to rest. What the user has typed in the
/// meantime is no sign of the agent.
fn last_sign(one: &Played) -> i64 {
    let asked = |act: &&Act| !matches!(act.what, What::Asked { .. });
    let acts = one.acts.iter().filter(asked);
    let acts = acts.flat_map(|act| [Some(&act.from), act.to.as_ref()]);
    let ends = one.endings.iter().map(|ending| Some(&ending.at));
    let signs = acts.chain(ends).flatten();
    signs.filter_map(|at| seconds(at)).max().unwrap_or(0)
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
    let Some((talk, _)) = actor.id.split_once(':') else {
        return actor.presence;
    };
    if one.end.is_some() {
        return actor.presence;
    }
    let mut all = all.iter().map(|one| &one.actor);
    let talk = all.find(|other| other.id == talk && other.agent == actor.agent);
    match talk.map(|talk| talk.presence) {
        Some(Presence::Quiet) | None => Presence::Quiet,
        Some(_) => Presence::Recent,
    }
}

fn is_marked_done(text: &str) -> bool {
    let state = title::read(text).state;
    state.is_some_and(|(stage, _)| stage == Stage::Done)
}
