//! Conversations as the user knows them: the files of one belong together, and
//! two that only have the same beginning are told apart. The rule itself is in
//! [`crate::work::goes_on`], and what it means for the cards and the trash is
//! decided in ADR-0068.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use super::replaced::replaced;
use super::trash::Cause;
use super::{Agent, Ask, Talk};
use crate::work::goes_on::{Family, Kind, Step, Trail};

/// A request or an answer, without its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// The same in a copy. If it has none of its own, the time in its place.
    pub id: String,
    pub at: String,
    /// When the last part of the same answer came.
    pub until: String,
    pub kind: Kind,
    /// It may have changed a file or made a commit.
    pub changes: bool,
}

/// What a conversation has to do with other files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kin {
    /// Ids of its older files, the oldest first. Its own is that of the newest.
    pub before: Vec<String>,
    /// When it went its own way, if it began with a copy of another one.
    pub forked_at: Option<String>,
    /// The latest of those that began with a copy of this one.
    pub fork: Option<Fork>,
    /// Which of its files begin with a copy of another conversation.
    pub copied: Vec<Copied>,
    /// A newer conversation has all of it, and the user wants to see both.
    pub part_of: Option<String>,
}

/// The beginning of a file that belongs to another conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    pub file: String,
    /// When the last thing in it happened.
    pub until: String,
    pub of: String,
}

/// A conversation that parted from another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fork {
    pub talk: String,
    pub at: String,
    /// Why the other one is not needed any more, if that is so.
    pub instead: Option<Cause>,
}

impl Talk {
    /// Also by the id of an older file.
    pub fn is(&self, id: &str) -> bool {
        self.id == id || self.kin.before.iter().any(|one| one == id)
    }

    /// The ids of its files, the oldest first.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        self.kin.before.iter().chain([&self.id])
    }

    /// Goes on with the next file. What was copied stands there once.
    fn go_on(&mut self, next: Talk) {
        let old = std::mem::replace(&mut self.id, next.id);
        if old != self.id {
            self.kin.before.push(old);
        }
        for (own, new) in [(&mut self.title, next.title), (&mut self.model, next.model)] {
            if !new.is_empty() {
                *own = new;
            }
        }
        if next.updated_at > self.updated_at {
            self.updated_at = next.updated_at;
        }
        let own = self.own_part(&next.course.trail);
        self.ask_on(next.requests, own);
        for offer in next.offers {
            if !self.offers.contains(&offer) {
                self.offers.push(offer);
            }
        }
        let course = &mut self.course;
        course.answers.extend(next.course.answers);
        course.trouble = next.course.trouble.or(course.trouble);
        if course.command.is_empty() {
            course.command = next.course.command;
        }
        course.trail = both(&course.trail, &next.course.trail);
    }

    /// When the next file begins to say something new.
    pub(super) fn own_part(&self, next: &[Mark]) -> Option<String> {
        let copied = self.course.trail.iter().map(|mark| &mark.id[..]);
        let copied: HashSet<&str> = copied.collect();
        let own = next.iter().filter(|mark| !copied.contains(&mark.id[..]));
        own.map(|mark| mark.at.clone()).min()
    }

    fn ask_on(&mut self, next: Vec<Ask>, own: Option<String>) {
        let second = next.get(1).map(|ask| ask.at.clone());
        for ask in next {
            let mut known = self.requests.iter();
            let place = known.position(|known| known.at == ask.at && known.text == ask.text);
            let place = match place {
                // The copy knows how it went on.
                Some(place) => place,
                None if !ask.summary || self.requests.is_empty() => {
                    self.requests.push(ask);
                    continue;
                }
                // The agent sums up and works on, still on the last request.
                None => {
                    let is_first = |own: &&String| second.as_ref().is_none_or(|next| *own < next);
                    let Some(own) = own.as_ref().filter(is_first) else {
                        continue;
                    };
                    let earlier = self.requests.iter().enumerate();
                    let earlier = earlier.filter(|(_, known)| known.at <= *own);
                    match earlier.max_by(|a, b| a.1.at.cmp(&b.1.at)) {
                        Some((last, _)) => last,
                        None => continue,
                    }
                }
            };
            let known = &mut self.requests[place];
            known.reply = ask.reply;
            if !ask.steps.is_empty() {
                known.steps = ask.steps;
            }
        }
        self.requests.sort_by(|a, b| a.at.cmp(&b.at));
    }
}

fn both(one: &Arc<Vec<Mark>>, other: &Arc<Vec<Mark>>) -> Arc<Vec<Mark>> {
    if other.is_empty() {
        return one.clone();
    }
    let mut all: Vec<Mark> = Vec::clone(one);
    let places = all.iter().enumerate();
    let places: HashMap<String, usize> = places.map(|(at, mark)| (mark.id.clone(), at)).collect();
    for mark in other.iter() {
        let Some(known) = places.get(&mark.id) else {
            all.push(mark.clone());
            continue;
        };
        let known = &mut all[*known];
        known.changes |= mark.changes;
        if known.until < mark.until {
            known.until.clone_from(&mark.until);
        }
    }
    all.sort_by(|a, b| a.at.cmp(&b.at));
    Arc::new(all)
}

/// A conversation that was moved to another folder has two files with one id.
pub fn once(talks: Vec<Talk>) -> Vec<Talk> {
    let mut places: HashMap<(Agent, String), usize> = HashMap::new();
    let mut once: Vec<Talk> = Vec::with_capacity(talks.len());
    for mut talk in talks {
        let name = (talk.agent, talk.id.clone());
        let Some(place) = places.get(&name) else {
            places.insert(name, once.len());
            once.push(talk);
            continue;
        };
        let known = &mut once[*place];
        // The later one goes on from the other.
        if talk.updated_at < known.updated_at {
            std::mem::swap(known, &mut talk);
        }
        known.go_on(talk);
    }
    once
}

/// Puts the files of each conversation together, and says which ones parted.
pub fn whole(talks: Vec<Talk>) -> Vec<Talk> {
    let talks = once(talks);
    let family = Family::of(&talks.iter().map(trail).collect::<Vec<_>>());
    let parted = family.parted().map(|pair| {
        let ends = (family.newest[pair.source], family.newest[pair.copy]);
        ((ends.0.min(ends.1), ends.0.max(ends.1)), pair.last.clone())
    });
    // The last moment that two of them have in common.
    let mut common: BTreeMap<(usize, usize), String> = BTreeMap::new();
    for (ends, last) in parted {
        let known = common.entry(ends).or_default();
        if *known < last {
            *known = last;
        }
    }
    let mut together: BTreeMap<usize, Vec<Talk>> = BTreeMap::new();
    let mut ids: Vec<String> = Vec::with_capacity(talks.len());
    for (at, talk) in talks.into_iter().enumerate() {
        ids.push(talk.id.clone());
        together.entry(family.newest[at]).or_default().push(talk);
    }
    let mut whole: BTreeMap<usize, Talk> = BTreeMap::new();
    for (newest, mut parts) in together {
        parts.sort_by_key(|part| (part.id == ids[newest], began(part).to_owned()));
        let joined = parts.into_iter().reduce(|mut whole, next| {
            whole.go_on(next);
            whole
        });
        whole.extend(joined.map(|talk| (newest, talk)));
    }
    for ((one, other), last) in common {
        part(&mut whole, one, other, &last);
    }
    note_copies(&mut whole, &family, &ids);
    whole.into_values().collect()
}

/// Notes until when files only repeat another conversation, and which.
fn note_copies(whole: &mut BTreeMap<usize, Talk>, family: &Family, ids: &[String]) {
    let mut copies: BTreeMap<usize, (&str, usize)> = BTreeMap::new();
    for pair in family.parted() {
        let known = copies.entry(pair.copy).or_default();
        if known.0 < &pair.last[..] {
            *known = (&pair.last, pair.source);
        }
    }
    for (copy, (until, source)) in copies {
        if let Some(talk) = whole.get_mut(&family.newest[copy]) {
            talk.kin.copied.push(Copied {
                file: ids[copy].clone(),
                until: until.to_owned(),
                of: ids[family.newest[source]].clone(),
            });
        }
    }
}

/// Notes that two conversations have the same beginning, up to `last`.
fn part(whole: &mut BTreeMap<usize, Talk>, one: usize, other: usize, last: &str) {
    let (Some(a), Some(b)) = (whole.get(&one), whole.get(&other)) else {
        return;
    };
    let rank = |talk: &Talk| {
        let own = own_part(talk, last).map(|mark| mark.at.clone()).min();
        (began(talk).to_owned(), own, talk.id.clone())
    };
    let is_older = rank(a) <= rank(b);
    let (older, newer) = if is_older { (a, b) } else { (b, a) };
    let Some(at) = rank(newer).1 else { return };
    let fork = Fork {
        instead: replaced(older, newer),
        talk: newer.id.clone(),
        at: at.clone(),
    };
    let (older, newer) = if is_older { (one, other) } else { (other, one) };
    if let Some(newer) = whole.get_mut(&newer) {
        let known = &mut newer.kin.forked_at;
        *known = known.take().max(Some(at));
    }
    if let Some(older) = whole.get_mut(&older) {
        let value = |fork: &Fork| (fork.instead.is_some(), fork.at.clone());
        let known = &mut older.kin.fork;
        if known
            .as_ref()
            .is_none_or(|known| value(known) < value(&fork))
        {
            *known = Some(fork);
        }
    }
}

fn own_part<'a>(talk: &'a Talk, last: &str) -> impl Iterator<Item = &'a Mark> {
    let trail = talk.course.trail.iter();
    trail.filter(move |mark| *mark.until > *last)
}

fn began(talk: &Talk) -> &str {
    let times = talk.course.trail.iter().map(|mark| &mark.at[..]);
    times.min().unwrap_or(&talk.updated_at)
}

/// Codex goes on in the same file, so nothing of it is looked at.
fn trail(talk: &Talk) -> Trail<'_> {
    let marks = talk.course.trail.iter();
    let marks = marks.filter(|_| talk.agent == Agent::Claude);
    let steps = marks.flat_map(|mark| {
        let step = |at| Step {
            id: &mark.id,
            at,
            kind: mark.kind,
        };
        let end = (mark.until != mark.at).then_some(&mark.until[..]);
        [Some(&mark.at[..]), end].into_iter().flatten().map(step)
    });
    Trail {
        id: &talk.id,
        began: began(talk),
        steps: steps.collect(),
    }
}

#[cfg(test)]
pub(super) mod tests;
