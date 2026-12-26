//! Whether a conversation is still needed beside a newer one. The program puts
//! one into the trash by itself, calls it old or names the one that has all of
//! it only if [`has_all`] says so, and this is the only place that decides it.
//! See ADR-0068.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::kin::Mark;
use super::trash::Cause;
use super::{Agent, Ask, Talk};
use crate::work::goes_on::Kind;

const ANSWERED: Kind = Kind::Answered { done: true };

/// The guard rail: every answer of the older one can be read in the newer one,
/// to its last part. One without any answer has nothing in common with another.
pub fn has_all(newer: &Talk, older: &Talk) -> bool {
    let own = &older.course.answers;
    let is_there =
        newer.agent == older.agent && !own.is_empty() && own.is_subset(&newer.course.answers);
    if !is_there {
        return false;
    }
    let ends = answers(newer).map(|mark| (&mark.id[..], &mark.until[..]));
    let ends: HashMap<&str, &str> = ends.collect();
    answers(older).all(|mark| {
        ends.get(&mark.id[..])
            .is_some_and(|end| **end >= *mark.until)
    })
}

/// Why nobody needs the older one any more, or `None`: then it stays.
pub(super) fn replaced(older: &Talk, newer: &Talk) -> Option<Cause> {
    if !has_all(newer, older) {
        return None;
    }
    let known: HashSet<&str> = newer.requests.iter().map(|ask| &ask.text[..]).collect();
    let mut left = older
        .own_requests()
        .filter(|ask| !known.contains(&ask.text[..]));
    let Some(first) = left.next() else {
        return Some(Cause::Copy);
    };
    let is_reworded = is_unanswered(older, first) && left.all(|ask| is_unanswered(older, ask));
    (is_reworded && takes_its_place(newer, older)).then_some(Cause::Resent)
}

/// Whether it is what the user said last, and nobody answered. Any other request
/// that is not in the newer one was only not copied.
fn is_unanswered(talk: &Talk, ask: &Ask) -> bool {
    let trail = &talk.course.trail;
    let last = trail.iter().rposition(|mark| mark.kind == ANSWERED);
    let mut later = trail.iter().skip(last.map_or(0, |last| last + 1));
    let is_later = later.any(|mark| mark.kind == Kind::Asked && mark.at == ask.at);
    // Codex has no trail.
    ask.reply.is_empty() && (trail.is_empty() || is_later)
}

/// Whether the user said the same in other words and went on with that: the
/// older one was over before, nothing in the project comes from it alone, and
/// the newer one got an answer of its own. If a time is missing, nobody can say
/// that.
fn takes_its_place(newer: &Talk, older: &Talk) -> bool {
    let trail = &older.course.trail;
    let Some(parted) = older.own_part(&newer.course.trail) else {
        return trail.is_empty() && newer.course.answers.len() > older.course.answers.len();
    };
    let changes = newer.course.trail.iter().filter(|mark| mark.changes);
    let known: HashSet<&str> = changes.map(|mark| &mark.id[..]).collect();
    trail.iter().all(|mark| {
        let is_over = !mark.at.is_empty() && mark.until < parted;
        is_over && (!mark.changes || known.contains(&mark.id[..]))
    }) && answers(newer).any(|mark| mark.at >= parted)
}

/// The newest one that makes another one unnecessary.
pub(super) struct NewerCopy {
    pub talk: String,
    pub cause: Cause,
    /// When somebody went on with it. `None` if nobody did, or nothing says so.
    pub on: Option<String>,
    /// The same for the first of them, if there are several.
    pub first: Option<String>,
}

/// For every conversation the newest one that has all of it, if there is one.
pub(super) fn newer_copies(talks: &[Talk]) -> Vec<Option<NewerCopy>> {
    let mut holders: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, talk) in talks.iter().enumerate() {
        for answer in &talk.course.answers {
            holders.entry(answer).or_default().push(index);
        }
    }
    // Of two that are the same, one has to stay.
    let age = |talk: &Talk| {
        let answers = talk.course.answers.len();
        (talk.updated_at.clone(), answers, talk.id.clone())
    };
    let newer = |(index, talk): (usize, &Talk)| {
        let first = talk.course.answers.first()?;
        let others = holders[first.as_str()]
            .iter()
            .filter(|other| **other != index);
        let others = others.map(|other| &talks[*other]);
        let others = others.filter(|other| other.id != talk.id && age(other) > age(talk));
        let copies = others.filter_map(|other| Some((other, replaced(talk, other)?)));
        let copies: Vec<(&Talk, Cause)> = copies.collect();
        let went_on = |copy: &Talk| talk.own_part(&copy.course.trail);
        let (newest, cause) = copies.iter().max_by_key(|(copy, _)| age(copy))?;
        Some(NewerCopy {
            talk: newest.id.clone(),
            cause: *cause,
            on: went_on(newest),
            first: copies.iter().map(|(copy, _)| went_on(copy)).min()?,
        })
    };
    talks.iter().enumerate().map(newer).collect()
}

/// Those of `staying` that began with a copy of `going` and show less of the
/// beginning. Once it is deleted, nobody can read what came before the copy.
pub fn losing_their_beginning<'a>(going: &Talk, staying: &[&'a Talk]) -> Vec<&'a Talk> {
    let ids = |talk: &'a Talk| answers(talk).map(|mark| &mark.id[..]);
    // The last things that were copied can be a request and an error.
    let said = |talk: &'a Talk| {
        let own = talk.course.trail.iter();
        own.filter(|mark| mark.id != mark.at && mark.kind != Kind::Other)
    };
    // Codex copies everything, and has no trail.
    let staying = staying.iter().copied();
    let staying: Vec<&Talk> = staying.filter(|talk| talk.agent == Agent::Claude).collect();
    let known: HashSet<&str> = staying.iter().flat_map(|talk| ids(talk)).collect();
    let lost = answers(going).filter(|mark| !known.contains(&mark.id[..]));
    let Some(lost) = lost.map(|mark| &mark.at).min() else {
        return Vec::new();
    };
    let loses = |talk: &&'a Talk| {
        let own: HashSet<&str> = said(talk).map(|mark| &mark.id[..]).collect();
        // What came after the last thing they share is not its beginning.
        let mut later = going.course.trail.iter().filter(|mark| mark.at > *lost);
        later.any(|mark| own.contains(&mark.id[..]))
    };
    staying.into_iter().filter(loses).collect()
}

fn answers(talk: &Talk) -> impl Iterator<Item = &Mark> {
    let trail = talk.course.trail.iter();
    trail.filter(|mark| mark.kind == ANSWERED)
}

#[cfg(test)]
mod tests;
