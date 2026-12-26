//! One conversation can have several records, see [`super::goes_on`]. Helpers are
//! copied with it. Here such records become one again, before anything is worked
//! out from them. Which ones belong together is known from the board
//! ([`crate::board::kin`]), so that nobody has to find it out twice, and both
//! always say the same.
//!
//! If both files got answers after they parted, they are two conversations.
//! Then what they share stays with the one it was copied from.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::links::{How, Parent};
use super::record::{Log, Record, Words};
use super::{Act, End};
use crate::board::kin::Copied;
use crate::board::{Agent, Talk};

/// Which files belong together, by their ids.
#[derive(Debug, Clone, Default)]
pub struct Files {
    /// The conversation of each file, which is called by the newest of them.
    newest: BTreeMap<String, String>,
    copied: BTreeMap<String, Copied>,
}

impl Files {
    pub fn of(talks: &[Talk]) -> Self {
        let own = |talk: &Talk| {
            let id = talk.id.clone();
            let files: Vec<String> = talk.files().cloned().collect();
            files.into_iter().map(move |file| (file, id.clone()))
        };
        let mut newest: BTreeMap<String, String> = talks.iter().flat_map(own).collect();
        // The board shows both, but what was done in both was done once.
        let parts = talks.iter().filter_map(|talk| {
            let whole = newest.get(talk.kin.part_of.as_ref()?)?;
            Some((talk.id.clone(), whole.clone()))
        });
        let parts: Vec<(String, String)> = parts.collect();
        newest.extend(parts);
        let copied = talks
            .iter()
            .flat_map(|talk| talk.kin.copied.iter().cloned());
        Files {
            newest,
            copied: copied.map(|copy| (copy.file.clone(), copy)).collect(),
        }
    }

    /// The conversation that a file belongs to.
    pub fn talk_of<'a>(&'a self, file: &'a str) -> &'a str {
        self.newest.get(file).map_or(file, String::as_str)
    }
}

/// Each conversation once, under the id of its newest record, with everything
/// that was done in it. Codex goes on in the same file, so its records stay as
/// they are.
pub fn whole(records: Vec<Record>, files: &Files) -> Vec<Record> {
    let is_claude = |record: &Record| record.agent == Agent::Claude;
    let (talks, others): (Vec<Record>, Vec<Record>) = records
        .into_iter()
        .partition(|record| is_claude(record) && record.helps.is_none());

    // In the order in which they came.
    let mut together: Vec<(String, Vec<Record>)> = Vec::new();
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    for mut talk in talks {
        if let Some(copy) = files.copied.get(&talk.id) {
            cut(&mut talk, &copy.until);
            let actor = copy.of.clone();
            let how = How::Copy;
            Arc::make_mut(&mut talk.log).parent = Some(Parent { actor, how });
        }
        // They only say which one is a copy, and that is known now.
        talk.answers.clear();
        let id = files.talk_of(&talk.id).to_owned();
        let place = *places.entry(id.clone()).or_insert(together.len());
        if place == together.len() {
            together.push((id, Vec::new()));
        }
        together[place].1.push(talk);
    }
    let mut talks: Vec<Record> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    for (newest, mut parts) in together {
        parts.sort_by_key(|part| (part.id == newest, began(part).to_owned()));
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

fn began(talk: &Record) -> &str {
    let acts = talk.log.acts.iter().map(|act| &act.from[..]);
    acts.min().unwrap_or(&talk.log.began_at)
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
    log.unsaid = logs.iter().any(|log| log.unsaid);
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
fn acts(older: &[Record], newest: &Log) -> Vec<Arc<Act>> {
    let known: BTreeSet<&str> = newest.acts.iter().map(|act| &act.id[..]).collect();
    let mut acts = newest.acts.clone();
    for act in older.iter().rev().flat_map(|part| &part.log.acts) {
        let mut act = act.clone();
        // Nobody would hear of its end any more.
        if act.end == End::Running && !known.contains(&act.id[..]) {
            Arc::make_mut(&mut act).end = End::Unclear;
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
        let id = act.what.whom().and_then(|name| names.get(name));
        if let Some(id) = id.map(|id| (*id).clone())
            && let Some(whom) = Arc::make_mut(act).what.whom_mut()
        {
            *whom = Some(id);
        }
    }
}

#[cfg(test)]
mod tests;
