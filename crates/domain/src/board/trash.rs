//! Tells conversations worth a card from those that came to nothing: nobody
//! answered them, or a newer copy says the same. Only the board forgets them.
//! Their files stay until the user deletes them, see ADR-0034.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::archived::Archived;
use super::binned::Binned;
use super::find::{QUOTE_CHARS, TITLE_CHARS};
use super::kin::{Mark, once, whole};
use super::{Agent, Board, Origin, Talk, shorten, title};

/// How a conversation went, besides the words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Course {
    /// One entry for everything the agent said or did, the same in a copy.
    pub answers: BTreeSet<String>,
    /// What went wrong last.
    pub trouble: Option<Cause>,
    /// The first command of a conversation without any request.
    pub command: String,
    /// Every request and answer in the order of the file. Only Claude Code
    /// copies them into other files, so it is empty for the others.
    pub trail: Arc<Vec<Mark>>,
}

/// Why a conversation is in the trash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The plan or the credit was used up.
    Limit,
    /// Nobody was signed in.
    Login,
    /// The service answered with an error.
    Failed,
    /// The user stopped it before the first answer.
    Interrupted,
    /// Nothing but a command such as `/model`.
    Command,
    /// No answer, and no hint why.
    Unanswered,
    /// A newer conversation has all its answers.
    Copy,
    /// The user changed a message and sent it again, which began a new one.
    /// Nothing in the project comes from the old one after that. Version 1.0.0
    /// does not know this word, so its files say `Copy`, see [`super::beyond`].
    Resent,
    /// The user put it there, see [`super::binned`].
    Moved,
}

/// One file of a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub talk: String,
    pub bytes: u64,
}

/// A conversation in the trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trashed {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    /// How it begins.
    pub opening: String,
    pub cause: Cause,
    /// The conversation that took its place, if it is a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newer: Option<String>,
    pub at: String,
    /// Size of all its files.
    pub bytes: u64,
    /// The files, the oldest first. All of them go, or none.
    #[serde(skip)]
    pub files: Vec<Piece>,
}

/// What must not end up in the trash.
#[derive(Debug, Clone, Default)]
pub struct Spared {
    /// Conversations that this program works with.
    pub talks: BTreeSet<String>,
    /// Conversations the user put back.
    pub put_back: BTreeSet<String>,
    /// These stay without an answer, too: the user did something to their card.
    pub unanswered: BTreeSet<String>,
    /// The cards that the user did something to stand for these. They stay,
    /// even if the user sent a message again and went on with another one.
    pub changed: BTreeSet<String>,
    /// Whatever happened later may still go on.
    pub active_since: String,
    /// These stay where they are.
    pub archived: Archived,
    /// These the user put into the trash, and they stay there until somebody
    /// goes on with them.
    pub binned: Vec<Binned>,
}

impl Spared {
    fn holds(&self, talk: &Talk) -> bool {
        let is_wanted = |id: &String| self.talks.contains(id) || self.put_back.contains(id);
        talk.files().any(is_wanted)
            || talk.updated_at > self.active_since
            || self.archived.holds(talk)
    }

    /// `on` is when somebody went on with a copy of all of it.
    fn is_binned(&self, talk: &Talk, on: Option<&str>) -> bool {
        let is_it = |one: &Binned| {
            one.agent == talk.agent
                && talk.updated_at <= one.at
                && on.is_none_or(|on| *on <= *one.since)
                && talk.files().any(|id| one.is(id))
        };
        self.binned.iter().any(is_it) && !self.archived.holds(talk)
    }
}

/// The conversations that are worth reading, and those that are not. Each one
/// is there once, with all its files.
pub fn sort_out(talks: Vec<Talk>, spared: &Spared) -> (Vec<Talk>, Vec<Trashed>) {
    let ((apart, files), mut trash) = split_copies(once(talks), spared);
    let mut kept = Vec::new();
    for talk in whole(files).into_iter().chain(apart) {
        match cause(&talk, spared) {
            Some((cause, newer)) => trash.push(Trashed::new(talk, cause, newer)),
            // A command alone says nothing about the project.
            None if talk.requests.is_empty() => {}
            None => kept.push(talk),
        }
    }
    lead_to_the_last(&mut trash);
    trash.sort_by(|a, b| b.at.cmp(&a.at));
    (kept, trash)
}

/// Those that are completely in a newer one: some the user put back, and the
/// others in the trash. In between are the files that are not.
type Split = ((Vec<Talk>, Vec<Talk>), Vec<Trashed>);

fn split_copies(talks: Vec<Talk>, spared: &Spared) -> Split {
    let copies = newer_copies(&talks).into_iter().zip(&talks);
    let copies = copies.map(|(newer, talk)| {
        let newer = newer?;
        Some((newer.id.clone(), talk.own_part(&newer.course.trail)))
    });
    let copies: Vec<Option<(String, Option<String>)>> = copies.collect();
    let (mut apart, mut files, mut trash) = (Vec::new(), Vec::new(), Vec::new());
    for (mut talk, copy) in talks.into_iter().zip(copies) {
        let Some((newer, on)) = copy else {
            files.push(talk);
            continue;
        };
        if spared.put_back.contains(&talk.id) || spared.is_binned(&talk, on.as_deref()) {
            // The user decided about this one, although the newer one says the same.
            talk.kin.forked_at = Some(talk.updated_at.clone());
            apart.push(talk);
        } else if spared.holds(&talk) {
            files.push(talk);
        } else {
            trash.push(Trashed::new(talk, Cause::Copy, Some(newer)));
        }
    }
    ((apart, files), trash)
}

/// Every conversation, whatever became of it. A complete copy of an older one
/// is there for itself, as in the trash.
pub fn all_of(talks: Vec<Talk>) -> Vec<Talk> {
    let ids = talks.iter().map(|talk| talk.id.clone()).collect();
    let spared = Spared {
        put_back: ids,
        ..Spared::default()
    };
    let (copies, files) = split_copies(once(talks), &spared).0;
    whole(files).into_iter().chain(copies).collect()
}

impl Trashed {
    fn new(talk: Talk, cause: Cause, newer: Option<String>) -> Self {
        let piece = |talk: &String| Piece {
            talk: talk.clone(),
            bytes: 0,
        };
        Trashed {
            agent: talk.agent,
            title: shorten(&talk.title, TITLE_CHARS),
            opening: shorten(talk.opening(), QUOTE_CHARS),
            cause,
            newer,
            files: talk.files().map(piece).collect(),
            at: talk.updated_at,
            bytes: 0,
            talk: talk.id,
        }
    }
}

/// Who changed a message three times wants to see the last one, and not another
/// one in the trash.
fn lead_to_the_last(trash: &mut [Trashed]) {
    let resent = trash.iter().filter(|item| item.cause == Cause::Resent);
    let next = resent.filter_map(|item| Some((item.talk.clone(), item.newer.clone()?)));
    let next: BTreeMap<String, String> = next.collect();
    for item in trash.iter_mut() {
        for _ in 0..next.len() {
            let Some(last) = item.newer.as_ref().and_then(|newer| next.get(newer)) else {
                break;
            };
            item.newer = Some(last.clone());
        }
    }
}

fn cause(talk: &Talk, spared: &Spared) -> Option<(Cause, Option<String>)> {
    if spared.is_binned(talk, None) {
        return Some((Cause::Moved, None));
    }
    if spared.holds(talk) {
        return None;
    }
    let touched = |known: &BTreeSet<String>| talk.files().any(|id| known.contains(id));
    let instead = talk.kin.fork.as_ref().filter(|fork| fork.instead);
    if let Some(fork) = instead.filter(|_| !touched(&spared.changed)) {
        return Some((Cause::Resent, Some(fork.talk.clone())));
    }
    // Whoever writes a mark into the title still needs it.
    let marked = title::read(&talk.title).state.is_some();
    if !talk.course.answers.is_empty() || marked || touched(&spared.unanswered) {
        return None;
    }
    let without_words = if talk.requests.is_empty() {
        Cause::Command
    } else {
        Cause::Unanswered
    };
    Some((talk.course.trouble.unwrap_or(without_words), None))
}

/// For every conversation the newest one that has all its answers, if there is
/// one. The words of the user do not count: the copy exists because they were
/// changed.
fn newer_copies(talks: &[Talk]) -> Vec<Option<&Talk>> {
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
        others
            .filter(|other| other.agent == talk.agent && other.id != talk.id)
            .filter(|other| age(other) > age(talk))
            .filter(|other| talk.course.answers.is_subset(&other.course.answers))
            .max_by_key(|other| age(other))
    };
    talks.iter().enumerate().map(newer).collect()
}

impl Board {
    /// Conversations without an answer that stay because the user did something
    /// to their card.
    pub fn talks_of_kept_cards(&self) -> BTreeSet<String> {
        let kept = self.cards.iter().filter(|card| card.is_kept());
        let own = kept.filter(|card| card.origin == Origin::Talk);
        own.flat_map(|card| card.sources.iter().map(|source| source.talk.clone()))
            .collect()
    }

    /// The conversations that those cards are called after.
    pub fn talks_of_changed_cards(&self) -> BTreeSet<String> {
        let kept = self.cards.iter().filter(|card| card.is_kept());
        let own = kept.filter(|card| card.origin == Origin::Talk);
        own.filter_map(|card| card.sources.first().map(|source| source.talk.clone()))
            .collect()
    }

    /// The user wants to see these on the board, whatever the rules say. With
    /// `false`, the rules decide again.
    pub fn put_talks_back(&mut self, talks: &[String], back: bool) {
        for talk in talks {
            let is_known = self.more.trash.iter().any(|item| item.talk == *talk);
            let is_known = (back && self.unbin(talk)) || is_known;
            if !back {
                self.more.put_back.remove(talk);
            } else if is_known {
                self.more.put_back.insert(talk.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests;
