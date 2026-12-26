//! One conversation can have several records. When Claude Code goes on with a
//! long one, it begins a new file, puts a copy of the last messages in front,
//! and never writes to the old one again (looked up on 2026-12-26). Helpers are
//! copied with it. Here such records become one again, before anything is worked
//! out from them.
//!
//! If both files got answers after they parted, they are two conversations.
//! Then what they share stays with the one it was copied from.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use super::links::{How, Parent};
use super::record::{Log, Record, Words};
use super::{Act, End, What};
use crate::board::Agent;

/// Each conversation once, under the id of its newest record, with everything
/// that was done in it. Codex goes on in the same file, so its records stay as
/// they are.
pub fn whole(records: Vec<Record>) -> Vec<Record> {
    let is_claude = |record: &Record| record.agent == Agent::Claude;
    let (talks, others): (Vec<Record>, Vec<Record>) = records
        .into_iter()
        .partition(|record| is_claude(record) && record.helps.is_none());
    let pairs = pairs(&talks);
    let next = next(&pairs, talks.len());
    let newest: Vec<usize> = (0..talks.len()).map(|at| last_of(&next, at)).collect();
    let cuts = cuts(&pairs, &newest);

    let ids: Vec<String> = talks.iter().map(|talk| talk.id.clone()).collect();
    let mut together: BTreeMap<usize, Vec<Record>> = BTreeMap::new();
    for (at, mut talk) in talks.into_iter().enumerate() {
        if let Some((last, source)) = cuts.get(&at) {
            cut(&mut talk, last);
            let actor = ids[newest[*source]].clone();
            let how = How::Copy;
            Arc::make_mut(&mut talk.log).parent = Some(Parent { actor, how });
        }
        // They only say which one is a copy, and that is known now.
        talk.answers.clear();
        together.entry(newest[at]).or_default().push(talk);
    }
    let mut talks: Vec<Record> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    for (newest, mut parts) in together {
        parts.sort_by_key(|part| (part.id == ids[newest], began(part).to_owned()));
        order.extend(parts.iter().map(|part| part.id.clone()));
        talks.extend(joined(parts));
    }
    let (helpers, others) = others
        .into_iter()
        .partition(|record| is_claude(record) && record.id.contains(':'));
    let helpers = once(helpers, &talks, &order);
    for talk in talks.iter_mut().filter(|talk| !talk.before.is_empty()) {
        name_helpers(talk, &helpers);
    }
    [talks, helpers, others].into_iter().flatten().collect()
}

/// Two records that hold the same answers.
struct Pair {
    /// The one that has more behind it: the source of the copy, or the first
    /// that went on if both are copies.
    source: usize,
    copy: usize,
    /// When the last thing happened that both have.
    last: String,
    /// When the copy went on from there.
    parted: Option<String>,
    /// Which one goes on. `None` if both do.
    newer: Option<usize>,
}

fn pairs(talks: &[Record]) -> Vec<Pair> {
    let mut holders: HashMap<&str, Vec<(usize, &Act)>> = HashMap::new();
    for (at, talk) in talks.iter().enumerate() {
        // Without an id of its own, it has the time in its place.
        let own = talk.log.acts.iter().filter(|act| act.id != act.from);
        let own = own.filter(|act| matches!(act.what, What::Asked { .. } | What::Answered { .. }));
        for act in own {
            holders.entry(&act.id).or_default().push((at, act));
        }
    }
    let mut shared: BTreeMap<(usize, usize), (&str, bool)> = BTreeMap::new();
    for held in holders.values() {
        let who: BTreeSet<usize> = held.iter().map(|(at, _)| *at).collect();
        let latest = held.iter().map(|(_, act)| &act.from[..]).max();
        let is_answer = held
            .iter()
            .any(|(_, act)| matches!(act.what, What::Answered { .. }));
        for one in &who {
            for other in who.range(one + 1..) {
                let known = shared.entry((*one, *other)).or_default();
                known.0 = known.0.max(latest.unwrap_or_default());
                known.1 |= is_answer;
            }
        }
    }
    let shared = shared.into_iter().filter(|(_, (_, is_sure))| *is_sure);
    shared
        .map(|((one, other), (last, _))| {
            let rank = |at: usize| (began(&talks[at]), after(&talks[at], last), &talks[at].id);
            let (source, copy) = match rank(one) <= rank(other) {
                true => (one, other),
                false => (other, one),
            };
            let goes_on = |one: usize, other: usize| goes_on(&talks[one], &talks[other], last);
            let newer = match (goes_on(source, copy), goes_on(copy, source)) {
                (true, true) => None,
                (true, false) => Some(source),
                _ => Some(copy),
            };
            Pair {
                source,
                copy,
                last: last.to_owned(),
                parted: after(&talks[copy], last).map(str::to_owned),
                newer,
            }
        })
        .collect()
}

fn began(talk: &Record) -> &str {
    let acts = talk.log.acts.iter().map(|act| &act.from[..]);
    acts.min().unwrap_or(&talk.log.began_at)
}

/// When something happened first after a moment.
fn after<'a>(talk: &'a Record, last: &str) -> Option<&'a str> {
    let acts = talk.log.acts.iter().map(|act| &act.from[..]);
    acts.filter(|from| *from > last).min()
}

/// Whether somebody worked on in it. What the user types last into the old one,
/// such as the wish to go on elsewhere, gets no answer there.
fn goes_on(talk: &Record, other: &Record, last: &str) -> bool {
    let parted = after(other, last);
    let later = talk.log.acts.iter().filter(|act| *act.from > *last);
    later.into_iter().any(|act| match act.what {
        What::Answered { .. } => act.end == End::Done,
        What::Asked { .. } => parted.is_some_and(|parted| *act.from > *parted),
        _ => false,
    })
}

/// For each record the one that goes on from it. If several do, it belongs to
/// the first of them, and the others are forks.
fn next(pairs: &[Pair], count: usize) -> Vec<Option<usize>> {
    let mut next: Vec<Option<(bool, &str, usize)>> = vec![None; count];
    for pair in pairs {
        let Some(newer) = pair.newer else { continue };
        let (older, parted) = match newer == pair.copy {
            true => (pair.source, pair.parted.as_deref()),
            // A copy in which nothing happened yet.
            false => (pair.copy, None),
        };
        let found = (parted.is_none(), parted.unwrap_or_default(), newer);
        next[older] = Some(next[older].map_or(found, |known| known.min(found)));
    }
    let next = next.into_iter();
    next.map(|found| found.map(|(_, _, at)| at)).collect()
}

fn last_of(next: &[Option<usize>], from: usize) -> usize {
    let after = std::iter::successors(Some(from), |at| next[*at]);
    // Records that name each other in a circle are no reason to stop here.
    after.take(next.len() + 1).last().unwrap_or(from)
}

/// Until when the records of a fork only repeat another conversation, and which.
fn cuts(pairs: &[Pair], newest: &[usize]) -> BTreeMap<usize, (String, usize)> {
    let mut cuts: BTreeMap<usize, (String, usize)> = BTreeMap::new();
    for pair in pairs {
        if newest[pair.source] != newest[pair.copy] {
            let known = cuts.entry(pair.copy).or_default();
            if known.0 < pair.last {
                *known = (pair.last.clone(), pair.source);
            }
        }
    }
    cuts
}

fn cut(record: &mut Record, last: &str) {
    last.clone_into(&mut record.copied_until);
    let log = Arc::make_mut(&mut record.log);
    log.acts.retain(|act| *act.from > *last);
    log.endings.retain(|ending| *ending.at > *last);
    for calls in [&mut log.dispatches, &mut log.helpers] {
        calls.retain(|call| *call.at > *last);
    }
    // It was not asked for by whoever began the other one.
    log.opening.clear();
    let first = log.acts.iter().map(|act| act.from.clone()).min();
    log.began_at = first.unwrap_or_else(|| log.active_at.clone());
}

/// The records of one conversation as a single one. The newest comes last.
fn joined(mut parts: Vec<Record>) -> Option<Record> {
    let mut newest = parts.pop()?;
    if parts.is_empty() {
        return Some(newest);
    }
    let own = newest.clone();
    newest.before = parts.iter().map(|part| part.id.clone()).collect();
    let (id, all) = (newest.id.clone(), parts.iter().chain([&own]));
    let logs: Vec<&Log> = all.clone().map(|part| &*part.log).collect();
    let log = Arc::make_mut(&mut newest.log);
    log.began_at = all.clone().map(|part| began(part).to_owned()).min()?;
    log.active_at = logs.iter().map(|log| log.active_at.clone()).max()?;
    log.opening = logs[0].opening.clone();
    // What it was copied from, if it is a fork. Its own records are itself.
    log.parent = logs.iter().find_map(|log| log.parent.clone());
    log.acts = acts(&parts, &own.log);
    log.dispatches = logs.iter().flat_map(|log| log.dispatches.clone()).collect();
    log.helpers = logs.iter().flat_map(|log| log.helpers.clone()).collect();
    for call in log.dispatches.iter_mut().chain(&mut log.helpers) {
        call.actor.clone_from(&id);
    }
    log.sent = logs.iter().flat_map(|log| log.sent.clone()).collect();
    log.received = logs.iter().flat_map(|log| log.received.clone()).collect();
    for letter in log.sent.iter_mut().chain(&mut log.received) {
        letter.actor.clone_from(&id);
    }
    log.started = logs.iter().flat_map(|log| log.started.clone()).collect();
    log.full = logs.iter().flat_map(|log| log.full.clone()).collect();
    log.limits = logs.iter().flat_map(|log| log.limits.clone()).collect();
    log.endings = logs.iter().flat_map(|log| log.endings.clone()).collect();
    log.endings.sort_by(|a, b| a.at.cmp(&b.at));
    log.endings.dedup();
    let words = all
        .clone()
        .map(|part| (&part.log.words, &part.copied_until));
    let said = words.clone().flat_map(|(words, until)| {
        let own = words.said.iter().filter(|quote| quote.at > *until);
        own.cloned()
    });
    let mut said: Vec<_> = said.collect();
    said.sort_by(|a, b| a.at.cmp(&b.at));
    said.dedup();
    log.words = Arc::new(Words {
        opening: logs[0].words.opening.clone(),
        said,
        acts: words.flat_map(|(words, _)| words.acts.clone()).collect(),
    });
    newest.copied_until.clear();
    Some(newest)
}

/// Everything that is in one of them. [`super::settle`] puts the same acts
/// together, and a newer record knows more about them, so it comes first.
fn acts(older: &[Record], newest: &Log) -> Vec<Act> {
    let known: BTreeSet<&str> = newest.acts.iter().map(|act| &act.id[..]).collect();
    let mut acts = newest.acts.clone();
    for act in older.iter().rev().flat_map(|part| &part.log.acts) {
        let mut act = act.clone();
        // Nobody would hear of its end any more.
        if act.end == End::Running && !known.contains(&act.id[..]) {
            act.end = End::Unclear;
        }
        acts.push(act);
    }
    acts
}

/// Each helper once. Its file is copied with the conversation, under the same
/// name. `order` has the records of the conversations, the newest last.
fn once(helpers: Vec<Record>, talks: &[Record], order: &[String]) -> Vec<Record> {
    let mut found: BTreeMap<String, Vec<Record>> = BTreeMap::new();
    for mut helper in helpers {
        let Some((talk, name)) = helper.id.split_once(':') else {
            continue;
        };
        let name = name.to_owned();
        if let Some(whole) = talks.iter().find(|one| one.is(talk)) {
            helper.helps = Some(whole.id.clone());
        }
        found.entry(name).or_default().push(helper);
    }
    let began = |helper: &Record| {
        let talk = talks
            .iter()
            .find(|one| Some(&one.id) == helper.helps.as_ref());
        talk.map(|talk| talk.log.began_at.clone())
    };
    let place = |helper: &Record| {
        let talk = helper.id.split(':').next();
        order.iter().position(|id| Some(&id[..]) == talk)
    };
    let mut all: Vec<Record> = Vec::new();
    for mut same in found.into_values() {
        // The fork began later than what it was copied from.
        same.sort_by_key(|helper| (began(helper), place(helper)));
        let mut kept: Vec<Record> = Vec::new();
        for mut helper in same {
            let own = kept.iter_mut().find(|one| one.helps == helper.helps);
            if let Some(known) = own {
                let size = |one: &Record| (one.log.active_at.clone(), one.log.acts.len());
                // The later file holds all of the earlier one.
                if size(&helper) >= size(known) {
                    std::mem::swap(known, &mut helper);
                }
                let mut before = std::mem::take(&mut helper.before);
                before.push(helper.id);
                known.before.extend(before);
                continue;
            }
            let ids: BTreeSet<&str> = kept
                .iter()
                .flat_map(|one| one.log.acts.iter().map(|act| &act.id[..]))
                .collect();
            let shared = helper
                .log
                .acts
                .iter()
                .filter(|act| ids.contains(&act.id[..]));
            if let Some(last) = shared.map(|act| act.from.clone()).max() {
                cut(&mut helper, &last);
                if helper.log.acts.is_empty() {
                    continue;
                }
            }
            kept.push(helper);
        }
        all.extend(kept);
    }
    all
}

/// The records name a helper only by its own part. The part before it says in
/// which of them it was begun.
fn name_helpers(talk: &mut Record, helpers: &[Record]) {
    let own = helpers
        .iter()
        .filter(|helper| helper.helps.as_ref() == Some(&talk.id));
    let names = own.filter_map(|helper| Some((helper.id.split_once(':')?.1, &helper.id)));
    let names: BTreeMap<&str, &String> = names.collect();
    for act in &mut Arc::make_mut(&mut talk.log).acts {
        if let What::Asked { by: whom } | What::Told { whom } | What::Started { whom, .. } =
            &mut act.what
            && let Some(id) = whom.as_ref().and_then(|name| names.get(&name[..]))
        {
            *whom = Some((*id).clone());
        }
    }
}

#[cfg(test)]
mod tests;
