//! One card for each conversation. A board that was saved before a conversation
//! went on in a new file, or by a version that took every file for one, has a
//! card for each of them. What the user did to any of those has to end up on
//! the one that is left.

use std::collections::{BTreeMap, BTreeSet};

use super::labels::same;
use super::numbering::Moved;
use super::trash::Cause;
use super::{Board, Card, Finding, Origin, Talk};

impl Card {
    fn is_moved(&self) -> bool {
        self.edited && self.found_stage != Some(self.stage)
    }

    /// Whether the user wrote the title, and the description.
    fn own_words(&self) -> (bool, bool) {
        match &self.more.given {
            Some(given) => (given.title != self.title, given.note != self.note),
            // Version 0.1.0 did not note how it was.
            None => (false, false),
        }
    }

    /// Takes over what the user did to the card of an older file. Where both
    /// say something, this one counts.
    fn follow_older(&mut self, older: Card) {
        let ((title, note), own) = (older.own_words(), self.own_words());
        if (title && !own.0) || (note && !own.1) {
            self.remember_words();
        }
        if title && !own.0 {
            self.title = older.title;
        }
        if note && !own.1 {
            self.note = older.note;
        }
        let was_moved = older.edited && older.found_stage != Some(older.stage);
        if was_moved && !self.is_moved() {
            // It moves on, or says that there is news, with the next finding.
            self.stage = older.stage;
            self.found_stage = older.found_stage;
            self.reason = older.reason;
            self.unsorted = older.unsorted;
            self.more.archived_at = older.more.archived_at;
            self.more.news = older.more.news;
        } else if older.edited && !self.edited {
            self.found_stage = Some(self.stage);
        }
        self.edited |= older.edited;
        if let Some(edit) = older.more.labels {
            let own = self.more.labels.as_ref().map(|edit| edit.added.clone());
            let own = own.unwrap_or_default();
            let has = |list: &[String], label: &str| list.iter().any(|one| same(one, label));
            let mut wanted = self.labels.clone();
            wanted.retain(|label| !has(&edit.removed, label) || has(&own, label));
            wanted.extend(edit.added);
            self.set_labels(&wanted);
        }
        self.more.weight = self.more.weight.or(older.more.weight);
        for claim in older.more.claims {
            self.claim(claim);
        }
        self.merged_into = self.merged_into.take().or(older.merged_into);
    }

    fn latest(&self) -> &str {
        let source = self.sources.first().map(|source| &source.at);
        source.unwrap_or(&self.updated_at)
    }
}

impl Board {
    /// Gives the cards of conversations the ids that these have now, and makes
    /// one out of those that belong to one conversation. Call it before
    /// `merge`, which takes a card without a finding for one that is gone, and
    /// after `throw_away`.
    pub fn join_talks(&mut self, findings: &[Finding], talks: &[Talk]) {
        self.know_kin(talks);
        let cards = self.cards.iter().filter(|card| card.origin == Origin::Talk);
        let moved = cards.filter_map(|card| {
            let id = self.id_of_talk(card, findings, talks)?;
            (id != card.id).then(|| (card.id.clone(), id))
        });
        let moved: BTreeMap<String, String> = moved.collect();
        if !moved.is_empty() {
            self.put_together(&moved);
        }
        self.name_newest();
    }

    /// The finding that stands for the conversation of a card.
    fn id_of_talk(&self, card: &Card, findings: &[Finding], talks: &[Talk]) -> Option<String> {
        let newest = |id: &str| {
            let is_copy = |talk: &str| {
                let mut copies = self.more.trash.iter();
                copies.find(|item| item.talk == talk && item.cause == Cause::Copy)
            };
            // A copy says nothing that is not in the newer one, too.
            let id = is_copy(id)
                .and_then(|item| item.newer.as_deref())
                .unwrap_or(id);
            talks.iter().find(|talk| talk.is(id))
        };
        let own = |finding: &&Finding| finding.origin == Origin::Talk;
        let has = |finding: &Finding, talk: &Talk| {
            let mut sources = finding.sources.iter();
            sources.any(|source| source.talk == talk.id)
        };
        let of = |talk: &Talk| findings.iter().filter(own).find(|one| has(one, talk));
        let Some(known) = findings.iter().filter(own).find(|one| one.id == card.id) else {
            let mut talks = card.sources.iter().filter_map(|one| newest(&one.talk));
            return talks.find_map(of).map(|one| one.id.clone());
        };
        // Two that parted and have the same name used to be one card, called
        // after the newer one. The older one keeps the id, but not the card.
        let latest = newest(&card.sources.first()?.talk)?;
        let is_fork = latest.kin.forked_at.is_some() && !has(known, latest);
        let id = &of(latest).filter(|_| is_fork)?.id;
        self.card(id).is_none().then(|| id.clone())
    }

    fn put_together(&mut self, moved: &BTreeMap<String, String>) {
        let targets: BTreeSet<&String> = moved.values().collect();
        let mut mine: BTreeMap<String, Option<String>> = BTreeMap::new();
        for target in targets {
            let id = |card: &Card| moved.get(&card.id).unwrap_or(&card.id).clone();
            let places = self.cards.iter().enumerate();
            let places = places.filter(|(_, card)| id(card) == *target);
            let places: Vec<usize> = places.map(|(at, _)| at).collect();
            let Some(first) = places.first().copied() else {
                continue;
            };
            let parts = places.iter().rev().map(|at| self.cards.remove(*at));
            let mut parts: Vec<Card> = parts.collect();
            parts.sort_by(|a, b| b.latest().cmp(a.latest()));
            let known = parts
                .iter()
                .map(|card| (card.id.clone(), (card.stage, card.unsorted)));
            let known: Vec<(String, _)> = known.collect();
            let whole = parts.into_iter().reduce(|mut whole, older| {
                whole.follow_older(older);
                whole
            });
            let Some(mut whole) = whole else { continue };
            // In another column, the place that the user gave it says nothing.
            let column = (whole.stage, whole.unsorted);
            let is_place = |id: &&String| known.iter().any(|one| one.0 == **id && one.1 == column);
            let place = self.more.mine.iter().find(is_place).cloned();
            for (id, _) in known {
                let stays = (place.as_ref() == Some(&id)).then(|| target.clone());
                mine.insert(id, stays);
            }
            // Its id is not that of another card before all of them have moved.
            whole.id = format!("\n{target}");
            self.cards.insert(first, whole);
        }
        for card in &mut self.cards {
            if let Some(id) = card.id.strip_prefix('\n') {
                card.id = id.to_owned();
            }
        }
        self.more.mine.retain_mut(|id| match mine.get(id) {
            Some(Some(new)) => {
                id.clone_from(new);
                true
            }
            Some(None) => false,
            None => true,
        });
        if let Some(list) = &mut self.more.suggested {
            let mut seen = BTreeSet::new();
            list.cards.retain_mut(|one| {
                if let Some(new) = moved.get(&one.id) {
                    one.id.clone_from(new);
                }
                seen.insert(one.id.clone())
            });
        }
        let step = moved
            .iter()
            .map(|(old, new)| (old.clone(), Some(new.clone())));
        self.more.numbering.step(step.collect::<Moved>());
    }

    /// Whatever names a conversation leads to its newest file from now on.
    pub fn name_newest(&mut self) {
        let mut cards = std::mem::take(&mut self.cards);
        for card in &mut cards {
            let mut seen = BTreeSet::new();
            for source in &mut card.sources {
                source.talk = self.newest_file(&source.talk).to_owned();
            }
            if card.origin == Origin::Model {
                let sources = &mut card.sources;
                sources.retain(|source| seen.insert(source.talk.clone()));
            }
            self.follow_claims(card);
        }
        self.cards = cards;
    }
}

#[cfg(test)]
mod tests;
