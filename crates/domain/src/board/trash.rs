//! Tells conversations worth a card from those that came to nothing: nobody
//! answered them, or a newer copy says the same. Only the board forgets them.
//! Their files stay until the user deletes them, see ADR-0034.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::archived::Archived;
use super::binned::Binned;
use super::find::{QUOTE_CHARS, TITLE_CHARS};
use super::kin::{Fork, Mark, once, whole};
use super::replaced::{NewerCopy, has_all, newer_copies};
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
    /// The user said the last message again in other words before anybody
    /// answered it, which began a new one with all the answers of this one.
    /// Version 1.0.0 does not know this word, so its files say `Copy`, see
    /// [`super::beyond`].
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
    /// The user deleted the one that took its place, so this is the last one
    /// with these words.
    #[serde(skip)]
    pub alone: bool,
}

/// What must not end up in the trash.
#[derive(Debug, Clone, Default)]
pub struct Spared {
    /// Conversations that this program works with.
    pub talks: BTreeSet<String>,
    /// Conversations the user put back, and when. Version 1.0.0 did not note
    /// that.
    pub put_back: BTreeMap<String, Option<String>>,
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
    /// These stay in the trash as well, see [`Alone`].
    pub alone: BTreeMap<String, Alone>,
}

/// About an old copy, noted when the user deleted the newer one. Nothing takes
/// its place any more, and it does not come back on its own for that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alone {
    /// Why it was in the trash.
    pub cause: Cause,
    /// When something happened in it last. Later, somebody goes on with it.
    pub at: String,
}

/// Why a conversation leaves the board.
struct Why {
    cause: Cause,
    newer: Option<String>,
    alone: bool,
}

impl From<Cause> for Why {
    fn from(cause: Cause) -> Self {
        Why {
            cause,
            newer: None,
            alone: false,
        }
    }
}

impl Spared {
    fn holds(&self, talk: &Talk) -> bool {
        let is_wanted = |id: &String| self.talks.contains(id) || self.put_back.contains_key(id);
        talk.files().any(is_wanted)
            || talk.updated_at > self.active_since
            || self.archived.holds(talk)
    }

    /// Whether the user put it beside a newer copy of all of it. If the first of
    /// these came later, somebody went on with it, and both are one.
    fn is_apart(&self, talk: &Talk, copy: &NewerCopy) -> bool {
        self.put_back.get(&talk.id).is_some_and(|back| {
            let times = back.as_ref().zip(copy.first.as_ref());
            times.is_none_or(|(back, first)| first <= back)
        })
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
    let ((apart, files), mut thrown) = split_copies(once(talks), spared);
    let mut kept = Vec::new();
    for talk in whole(files).into_iter().chain(apart) {
        match why(&talk, spared) {
            Some(why) => thrown.push((talk, why)),
            // A command alone says nothing about the project.
            None if talk.requests.is_empty() => {}
            None => kept.push(talk),
        }
    }
    lead_to_the_last(&mut thrown, &kept);
    let trash = thrown.into_iter();
    let trash = trash.map(|(talk, why)| Trashed::new(talk, why));
    let mut trash: Vec<Trashed> = trash.collect();
    trash.sort_by(|a, b| b.at.cmp(&a.at));
    (kept, trash)
}

/// Those that are completely in a newer one: some the user put back, and the
/// others in the trash. In between are the files that are not.
type Split = ((Vec<Talk>, Vec<Talk>), Vec<(Talk, Why)>);

fn split_copies(talks: Vec<Talk>, spared: &Spared) -> Split {
    let copies = newer_copies(&talks);
    let (mut apart, mut files, mut thrown) = (Vec::new(), Vec::new(), Vec::new());
    for (mut talk, copy) in talks.into_iter().zip(copies) {
        let Some(copy) = copy else {
            files.push(talk);
            continue;
        };
        let is_changed = copy.cause == Cause::Resent && spared.changed.contains(&talk.id);
        if spared.is_apart(&talk, &copy) || spared.is_binned(&talk, copy.on.as_deref()) {
            // The user decided about this one, although the newer one says the same.
            talk.kin.forked_at = Some(talk.updated_at.clone());
            // It has a last question that is only here, so the other one parted.
            let parted = copy.on.filter(|_| copy.cause == Cause::Resent);
            talk.kin.fork = parted.map(|at| Fork {
                talk: copy.talk.clone(),
                at,
                instead: None,
            });
            talk.kin.part_of = Some(copy.talk);
            apart.push(talk);
        } else if spared.holds(&talk) || is_changed {
            files.push(talk);
        } else {
            let why = Why {
                newer: Some(copy.talk),
                ..Why::from(copy.cause)
            };
            thrown.push((talk, why));
        }
    }
    ((apart, files), thrown)
}

/// Every conversation, whatever became of it. A complete copy of an older one
/// is there for itself, as in the trash.
pub fn all_of(talks: Vec<Talk>) -> Vec<Talk> {
    let ids = talks.iter().map(|talk| (talk.id.clone(), None)).collect();
    let spared = Spared {
        put_back: ids,
        ..Spared::default()
    };
    let (copies, files) = split_copies(once(talks), &spared).0;
    whole(files).into_iter().chain(copies).collect()
}

impl Trashed {
    fn new(talk: Talk, why: Why) -> Self {
        let piece = |talk: &String| Piece {
            talk: talk.clone(),
            bytes: 0,
        };
        Trashed {
            agent: talk.agent,
            title: shorten(&talk.title, TITLE_CHARS),
            opening: shorten(talk.opening(), QUOTE_CHARS),
            cause: why.cause,
            newer: why.newer,
            alone: why.alone,
            files: talk.files().map(piece).collect(),
            at: talk.updated_at,
            bytes: 0,
            talk: talk.id,
        }
    }
}

/// Who changed a message three times wants to see the last one, and not another
/// one in the trash. A copy keeps the name of the one it is a copy of. Whatever
/// is named goes by the newest of its files.
fn lead_to_the_last(thrown: &mut [(Talk, Why)], kept: &[Talk]) {
    let all = || kept.iter().chain(thrown.iter().map(|(talk, _)| talk));
    let find = |id: &str| all().find(|talk| talk.is(id));
    let resent = |talk: &Talk| {
        let mut resent = thrown.iter().filter(|(_, why)| why.cause == Cause::Resent);
        let (_, why) = resent.find(|(one, _)| one.id == talk.id)?;
        find(why.newer.as_ref()?)
    };
    let last = thrown.iter().map(|(talk, why)| {
        let mut newer = find(why.newer.as_ref()?)?;
        for _ in 0..thrown.len() {
            let is_resent = why.cause == Cause::Resent;
            let next = is_resent.then(|| resent(newer)).flatten();
            let Some(next) = next.filter(|next| has_all(next, talk)) else {
                break;
            };
            newer = next;
        }
        Some(newer.id.clone())
    });
    let last: Vec<Option<String>> = last.collect();
    for ((_, why), last) in thrown.iter_mut().zip(last) {
        why.newer = last.or(why.newer.take());
    }
}

/// Why the rules put it into the trash, if they do.
fn why(talk: &Talk, spared: &Spared) -> Option<Why> {
    if spared.is_binned(talk, None) {
        return Some(Cause::Moved.into());
    }
    if spared.holds(talk) {
        return None;
    }
    let touched = |known: &BTreeSet<String>| talk.files().any(|id| known.contains(id));
    let fork = talk.kin.fork.as_ref();
    let instead = fork.and_then(|fork| Some((fork.instead?, &fork.talk)));
    if let Some((cause, newer)) = instead.filter(|_| !touched(&spared.changed)) {
        return Some(Why {
            newer: Some(newer.clone()),
            ..Why::from(cause)
        });
    }
    let alone = spared.alone.get(&talk.id);
    if let Some(known) = alone.filter(|known| talk.updated_at <= known.at) {
        return Some(Why {
            alone: true,
            ..Why::from(known.cause)
        });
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
    Some(talk.course.trouble.unwrap_or(without_words).into())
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

    /// What the user said about conversations. The rest is up to the caller.
    pub fn spared(&self) -> Spared {
        let back = self.more.put_back.iter();
        let since = |id: &String| self.beyond.back.get(id).cloned();
        Spared {
            put_back: back.map(|id| (id.clone(), since(id))).collect(),
            unanswered: self.talks_of_kept_cards(),
            changed: self.talks_of_changed_cards(),
            binned: self.beyond.binned.clone(),
            alone: self.beyond.alone.clone(),
            ..Spared::default()
        }
    }

    /// The user wants to see these on the board, whatever the rules say. With
    /// `false`, the rules decide again. What only the user had put into the
    /// trash is as before, so nothing is noted about it.
    pub fn put_talks_back(&mut self, talks: &[String], back: bool, now: &str) {
        for talk in talks {
            if !back {
                self.more.put_back.remove(talk);
                self.beyond.back.remove(talk);
            } else if !self.unbin(talk) && self.more.trash.iter().any(|item| item.talk == *talk) {
                self.more.put_back.insert(talk.clone());
                self.beyond.back.insert(talk.clone(), now.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests;
