//! Conversations that the user put into the trash. Their files stay where they
//! are, and so do their cards, which are only not shown. So nothing about a
//! card has to be brought back. See ADR-0069.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::beyond::Link;
use super::find::{QUOTE_CHARS, TITLE_CHARS};
use super::more::is_default;
use super::trash::{Cause, Piece, Trashed};
use super::{Agent, Board, Card, Origin, Source, Talk, shorten};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binned {
    pub agent: Agent,
    pub talk: String,
    #[serde(default)]
    pub title: String,
    /// How it begins.
    #[serde(default)]
    pub opening: String,
    /// When something happened in it last. If something happens later, somebody
    /// goes on with it.
    pub at: String,
    /// When the user put it there.
    #[serde(default)]
    pub since: String,
    /// Its files, the oldest first.
    #[serde(default)]
    pub files: Vec<Piece>,
    /// The last scan did not find it, so there is nothing to show or to delete.
    #[serde(default, skip_serializing_if = "is_default")]
    pub missing: bool,
}

impl Binned {
    fn of(talk: &Talk, now: &str) -> Self {
        let files = talk.files().map(|id| Piece {
            talk: id.clone(),
            bytes: 0,
        });
        Binned {
            agent: talk.agent,
            talk: talk.id.clone(),
            title: shorten(&talk.title, TITLE_CHARS),
            opening: shorten(talk.opening(), QUOTE_CHARS),
            at: talk.updated_at.clone(),
            since: now.to_owned(),
            files: files.collect(),
            missing: false,
        }
    }

    /// By the id of any of its files.
    pub fn is(&self, talk: &str) -> bool {
        self.talk == talk || self.files.iter().any(|file| file.talk == talk)
    }

    fn holds(&self, talk: &Talk) -> bool {
        self.agent == talk.agent && talk.files().any(|id| self.is(id))
    }

    /// How it stands in the list of the trash.
    pub fn shown(&self) -> Trashed {
        Trashed {
            agent: self.agent,
            talk: self.talk.clone(),
            title: self.title.clone(),
            opening: self.opening.clone(),
            cause: Cause::Moved,
            newer: None,
            at: self.at.clone(),
            bytes: self.files.iter().map(|file| file.bytes).sum(),
            files: self.files.clone(),
            alone: false,
        }
    }
}

impl Board {
    /// Puts a conversation into the trash. Whatever they said about it before
    /// counts again when it comes back.
    pub fn bin(&mut self, talk: &Talk, now: &str) {
        let binned = &mut self.beyond.binned;
        binned.retain(|one| !one.holds(talk));
        binned.insert(0, Binned::of(talk, now));
        self.beyond.returned.retain(|one| !talk.is(&one.talk));
    }

    /// Takes one out of the trash again. `false` if it is not there.
    pub(super) fn unbin(&mut self, talk: &str) -> bool {
        let binned = &mut self.beyond.binned;
        let before = binned.len();
        binned.retain(|one| !one.is(talk));
        binned.len() < before
    }

    /// What a scan found out about those in the trash.
    pub(super) fn know_binned(&mut self, trash: &[Trashed]) {
        for one in &mut self.beyond.binned {
            let mut known = trash.iter().filter(|item| item.agent == one.agent);
            let found = known.find(|item| one.is(&item.talk));
            one.missing = found.is_none();
            if let Some(item) = found {
                one.talk.clone_from(&item.talk);
                one.title.clone_from(&item.title);
                one.files.clone_from(&item.files);
            }
        }
    }

    /// Somebody went on with one of them, so it belongs on the board again.
    /// `is_archived` for those that the user put into the archive meanwhile,
    /// with the desktop app: they are safe there. `talks` are those outside of
    /// the trash. Call it after `throw_away`.
    pub fn take_out_used(&mut self, talks: &[Talk], is_archived: impl Fn(&Talk) -> bool) {
        let mut returned = Vec::new();
        let rules = &self.more.trash;
        self.beyond.binned.retain(|one| {
            // Somebody went on in another file that begins with all of it.
            let mut copies = rules.iter().filter(|item| item.newer.is_some());
            let copy = copies.find(|item| item.agent == one.agent && one.is(&item.talk));
            let newer = copy.and_then(|item| item.newer.as_ref());
            let is_newer = |talk: &Talk| newer.is_some_and(|id| talk.is(id));
            let mut talks = talks.iter();
            let Some(talk) = talks.find(|talk| one.holds(talk) || is_newer(talk)) else {
                return true;
            };
            if is_archived(talk) {
                return false;
            }
            // Otherwise the scan began before it was put there.
            let is_used = talk.updated_at > one.at;
            if is_used {
                returned.push(Link {
                    agent: talk.agent,
                    talk: talk.id.clone(),
                    title: talk.name(),
                    at: talk.updated_at.clone(),
                });
            }
            !is_used
        });
        self.beyond.returned.extend(returned);
    }

    /// The files of these were deleted for good, so their cards go, too.
    /// `talks` are the ids of all the files.
    pub(super) fn forget_binned(&mut self, talks: &[String]) {
        let is_gone = |one: &Binned| talks.iter().any(|talk| one.is(talk));
        if !self.beyond.binned.iter().any(is_gone) {
            return;
        }
        let own = self.cards.iter();
        let own = own.filter(|card| self.stands_for(card, is_gone));
        let own: BTreeSet<String> = own.map(|card| card.id.clone()).collect();
        self.cards.retain(|card| !own.contains(&card.id));
        self.more.mine.retain(|id| !own.contains(id));
        let gone = self.beyond.binned.extract_if(.., |one| is_gone(one));
        let gone = gone.flat_map(|one| one.files.into_iter().map(|file| file.talk));
        let gone: Vec<String> = gone.collect();
        self.beyond.deleted.extend(gone);
        let sources = self.cards.iter().flat_map(|card| &card.sources);
        let named: BTreeSet<&String> = sources.map(|source| &source.talk).collect();
        self.beyond.deleted.retain(|id| named.contains(id));
    }

    /// Whether all that a card stands for is in the trash, because the user put
    /// it there.
    pub fn is_binned(&self, card: &Card) -> bool {
        self.stands_for(card, |_| true)
    }

    /// Whether these are all that a card stands for, besides those that are
    /// already deleted.
    fn stands_for(&self, card: &Card, wanted: impl Fn(&Binned) -> bool) -> bool {
        let is_there = |source: &Source| {
            let mut binned = self.beyond.binned.iter().filter(|one| wanted(one));
            binned.any(|one| one.agent == source.agent && one.is(&source.talk))
        };
        let is_deleted = |source: &Source| self.beyond.deleted.contains(&source.talk);
        let mut sources = card.sources.iter();
        // A model writes one card for several conversations.
        matches!(card.origin, Origin::Talk | Origin::Leftover | Origin::Model)
            && card.sources.iter().any(is_there)
            && sources.all(|source| is_there(source) || is_deleted(source))
    }

    /// Cards that stay without a finding: the user did something to them, or
    /// only put their conversation into the trash.
    pub(super) fn kept_cards(&self) -> BTreeSet<String> {
        let is_there = |card: &Card| self.stands_for(card, |one| !one.missing);
        let cards = self.cards.iter();
        let kept = cards.filter(|card| card.is_kept() || is_there(card));
        kept.map(|card| card.id.clone()).collect()
    }

    /// Those that are not shown now keep their place in an order that somebody
    /// made without seeing them: behind the same card as before.
    pub(super) fn with_binned(&self, mut order: Vec<String>) -> Vec<String> {
        let mine = &self.more.mine;
        for (at, id) in mine.iter().enumerate() {
            let is_binned = self.card(id).is_some_and(|card| self.is_binned(card));
            if !is_binned || order.contains(id) {
                continue;
            }
            let before = mine[..at].iter().rev();
            let mut before = before.filter_map(|id| order.iter().position(|one| one == id));
            let place = before.next().map_or(0, |place| place + 1);
            order.insert(place, id.clone());
        }
        order
    }
}

#[cfg(test)]
mod tests;
