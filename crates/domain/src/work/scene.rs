//! Puts the records of all conversations together: who started whom, who wrote
//! to whom, and which acts are only the history of a copy.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use super::links::{Dispatch, How, Opening, Parent, Said, Start, copied, dispatched};
use super::names::names;
use super::places::placed;
use super::presence::{Presence, presence};
use super::record::{Ending, Log, Record, Words, named_helpers};
use super::{Act, Actor, End, What, end_lost, settle};
use crate::time::seconds;

/// An actor with everything it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Played {
    pub actor: Actor,
    /// Ids of the older records it is made of, see [`super::whole`].
    pub before: Vec<String>,
    pub acts: Vec<Act>,
    /// The step of the task list that is worked on.
    pub step: Option<String>,
    /// How the call ended that started a helper. `None` for a conversation, and
    /// if nobody knows the call.
    pub end: Option<End>,
    /// Where it came to rest, in the order of time.
    pub endings: Vec<Ending>,
    /// Calls that failed because the disk is full.
    pub full: BTreeSet<String>,
    pub words: Arc<Words>,
    /// The words up to this moment belong to the conversation it was copied
    /// from. Empty if all of them are its own.
    pub copied_until: String,
}

impl Played {
    /// Also by the id of an older record.
    pub fn is(&self, id: &str) -> bool {
        self.actor.id == id || self.before.iter().any(|one| one == id)
    }
}

/// Everybody and what they did, whoever was active last first. `roots` are the
/// work trees of the project.
pub fn scene(records: &[Record], roots: &[PathBuf], now: i64) -> Vec<Played> {
    let ties = Ties::new(records);
    let mut played: Vec<Played> = Vec::new();
    // A helper runs as long as the call that started it.
    let mut ends: BTreeMap<String, (End, Option<String>)> = BTreeMap::new();
    let (talks, mut helpers): (Vec<&Record>, Vec<&Record>) =
        records.iter().partition(|record| record.helps.is_none());
    // A helper can have helpers of its own, and began before them.
    helpers.sort_by(|a, b| a.log.began_at.cmp(&b.log.began_at));
    for record in talks.into_iter().chain(helpers) {
        let known = |of: &Record| presence(of.agent, of.open, &of.log.active_at, now);
        let call = ends.get(&record.id);
        let is_back = call.is_some_and(|(_, to)| is_back(&record.log, to.as_deref()));
        let presence = match &record.helps {
            Some(_) if call.is_some_and(|(end, _)| *end == End::Running) => Presence::Busy,
            // Its conversation says at least whether it can still go on.
            Some(talk) if is_back => match ties.records.get(&talk[..]) {
                Some(talk) if known(talk) != Presence::Quiet && !outlived(record, talk.since) => {
                    Presence::Recent
                }
                _ => Presence::Quiet,
            },
            Some(_) => Presence::Quiet,
            None => known(record),
        };
        let end = call.map(|(end, _)| *end).filter(|_| !is_back);
        let mut acts = settle(record.log.acts.clone(), presence);
        let talk = record.helps.as_ref();
        let talk = talk.map_or(Some(record), |talk| ties.records.get(&talk[..]).copied());
        end_lost(
            &mut acts,
            talk.and_then(|talk| talk.since),
            &record.log.limits,
            now,
        );
        let mut copied_until = ties.cut_history(record, &mut acts);
        if copied_until.is_empty() {
            copied_until.clone_from(&record.copied_until);
        }
        for act in &mut acts {
            act.actor.clone_from(&record.id);
            ties.resolve(record, act);
            if let What::Edited { folder, path } = &mut act.what
                && let Some((root, inside)) = placed(path, roots)
            {
                (*folder, *path) = (Some(root), inside);
            }
        }
        ends.extend(acts.iter().filter_map(|act| match &act.what {
            What::Started { whom, .. } => Some((whom.clone()?, (act.end, act.to.clone()))),
            _ => None,
        }));
        let known = |text: &String| (!text.is_empty()).then(|| text.clone());
        played.push(Played {
            actor: Actor {
                agent: record.agent,
                id: record.id.clone(),
                title: record.title.clone(),
                model: known(&record.log.model),
                folder: record.folder.clone(),
                branch: known(&record.log.branch),
                parent: ties.parents.get(&record.id).cloned(),
                presence,
                began_at: record.log.began_at.clone(),
                active_at: record.log.active_at.clone(),
            },
            before: record.before.clone(),
            acts,
            step: record.log.step.clone(),
            end: end.filter(|_| record.helps.is_some()),
            endings: {
                let all = record.log.endings.iter();
                all.filter(|one| one.at > copied_until).cloned().collect()
            },
            full: record.log.full.clone(),
            words: record.log.words.clone(),
            copied_until,
        });
    }
    played.sort_by(|a, b| b.actor.active_at.cmp(&a.actor.active_at));
    played
}

/// Whether a helper goes on after its call has ended, because somebody wrote to
/// it. Its own record says when it comes to rest again.
fn is_back(log: &Log, ended: Option<&str>) -> bool {
    let latest = log.acts.iter().map(|act| &act.from[..]).max();
    let (Some(latest), Some(ended)) = (latest, ended) else {
        return false;
    };
    latest > ended && !log.endings.iter().any(|ending| *ending.at >= *latest)
}

/// Whether the program was started again after the last thing it did.
fn outlived(record: &Record, since: Option<i64>) -> bool {
    let last = seconds(&record.log.active_at);
    since.is_some_and(|since| last.is_some_and(|last| last < since))
}

/// What connects the records.
struct Ties<'a> {
    /// Also by the ids of older records.
    records: BTreeMap<&'a str, &'a Record>,
    parents: BTreeMap<String, Parent>,
    /// Conversations and helpers by the call that started them.
    children: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
}

impl<'a> Ties<'a> {
    fn new(records: &'a [Record]) -> Self {
        let by_id: BTreeMap<&str, &Record> = records
            .iter()
            .flat_map(|record| {
                let ids = record.before.iter().chain([&record.id]);
                ids.map(move |id| (&id[..], record))
            })
            .collect();
        let calls = |of: fn(&Record) -> &Vec<Dispatch>| {
            let calls = records.iter().flat_map(of);
            calls.cloned().collect::<Vec<_>>()
        };
        let openings = |helpers: bool| {
            let these = records.iter();
            let these = these.filter(|record| record.helps.is_some() == helpers);
            let openings = these.map(|record| Opening {
                actor: record.id.clone(),
                at: record.log.began_at.clone(),
                text: record.log.opening.clone(),
            });
            openings.collect::<Vec<_>>()
        };
        let said: Vec<Said> = records
            .iter()
            .filter(|record| record.helps.is_none())
            .map(|record| Said {
                actor: &record.id,
                active_at: &record.log.active_at,
                answers: &record.answers,
            })
            .collect();
        let starts = dispatched(&calls(|one| &one.log.dispatches), &openings(false));
        let helped = dispatched(&calls(|one| &one.log.helpers), &openings(true));

        let named = named_helpers(records);

        // Whatever is written down counts more than what was compared.
        let mut parents = copied(&said);
        for (child, Start { actor, .. }) in &starts {
            let (actor, how) = (actor.clone(), How::Instructions);
            parents.insert(child.clone(), Parent { actor, how });
        }
        for record in records {
            let compared = helped.get(&record.id).map(|start| &start.actor);
            let caller = named.get(&record.id).copied().or(compared);
            let helps = record.helps.as_ref().map(|talk| Parent {
                actor: caller.unwrap_or(talk).clone(),
                how: How::Helper,
            });
            if let Some(parent) = helps.or_else(|| record.log.parent.clone()) {
                parents.insert(record.id.clone(), parent);
            }
        }

        let all = |letters: fn(&Record) -> &Vec<_>| {
            let letters = records.iter().flat_map(letters);
            letters.cloned().collect::<Vec<_>>()
        };
        let mut names = names(&all(|one| &one.log.sent), &all(|one| &one.log.received));
        for (child, start) in &starts {
            let parent = by_id.get(&start.actor[..]);
            if let Some(name) = parent.and_then(|parent| parent.log.started.get(&start.call)) {
                names.insert(name.clone(), child.clone());
            }
        }
        Ties {
            records: by_id,
            parents,
            children: starts
                .into_iter()
                .chain(helped)
                .map(|(child, start)| (start.call, child))
                .collect(),
            names,
        }
    }

    /// A copy begins with everything that happened before it was made. That
    /// belongs to the conversation it was copied from. Returns until when, or
    /// nothing.
    fn cut_history(&self, record: &Record, acts: &mut Vec<Act>) -> String {
        let parent = self.parents.get(&record.id);
        let parent = parent.filter(|parent| parent.how == How::Copy);
        let Some(source) = parent.and_then(|parent| self.records.get(&parent.actor[..])) else {
            return String::new();
        };
        let known: BTreeSet<&str> = source.log.acts.iter().map(|act| &act.id[..]).collect();
        let shared = acts.iter().filter(|act| known.contains(&act.id[..]));
        let last = shared.map(|act| act.from.clone()).max().unwrap_or_default();
        acts.retain(|act| act.from > last);
        last
    }

    /// Replaces the names of the program by the ids of the conversations.
    fn resolve(&self, record: &Record, act: &mut Act) {
        let talk = record.talk();
        let find = |name: &str| {
            let own = format!("{talk}:{name}");
            let ids = [name, &own[..]];
            let found = ids.into_iter().find_map(|id| self.records.get(id));
            let found = found.map(|record| record.id.clone());
            found.or_else(|| self.names.get(name).cloned())
        };
        match &mut act.what {
            What::Asked { by: name } | What::Told { whom: name } => {
                *name = name.take().and_then(|name| find(&name));
            }
            What::Started { whom, .. } => {
                let child = self.children.get(&act.id).cloned();
                *whom = child.or_else(|| whom.take().and_then(|name| find(&name)));
                let log = &record.log;
                let is_talk = log.dispatches.iter().any(|call| call.id == act.id);
                // Proposed to the user, and nobody took it.
                if is_talk && whom.is_none() && !log.started.contains_key(&act.id) {
                    let name = "proposal".to_owned();
                    act.what = What::Other { name };
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
