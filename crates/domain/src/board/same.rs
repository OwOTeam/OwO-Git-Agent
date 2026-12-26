//! Recognises the card of a line after somebody changed its marks.
//!
//! The id of a card comes from the words of its line, and the marks are among
//! them. Boards are saved with these ids, so the way they are worked out has to
//! stay as it is. So `[WIP] Export` has another id than `Export`, and the card
//! takes it over here, before the findings of a scan are merged. The path of the
//! file is in the id as well, see [`super::renamed`] for a file that was renamed.

use std::collections::{BTreeMap, BTreeSet};

use super::away::Branches;
use super::numbering::Moved;
use super::{Board, Card, Finding, Paper, Reason, Stage};
use crate::diff::fingerprint;
use group::Group;

/// Stands for the words of a line without its marks.
fn words(path: &str, title: &str, note: &str) -> String {
    fingerprint(format!("{path}\n{title}\n{note}").as_bytes())
}

impl Card {
    /// Whether it stands for one line of a file.
    pub(super) fn is_line(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.line.is_some())
    }

    /// The title and the description by the rules, also if the user gave the card
    /// others.
    pub(super) fn read_words(&self) -> (&str, &str) {
        match &self.more.given {
            Some(given) => (&given.title, &given.note),
            None => (&self.title, &self.note),
        }
    }

    /// Stands for the words of its line.
    pub(super) fn line_words(&self) -> Option<String> {
        self.line_words_in(&self.file.as_ref()?.path)
    }

    /// The same if its file is called `path` now.
    fn line_words_in(&self, path: &str) -> Option<String> {
        let (title, note) = self.read_words();
        self.is_line().then(|| words(path, title, note))
    }

    /// Where its line put it at the last scan.
    pub(super) fn stage_of_line(&self) -> Stage {
        self.found_stage.unwrap_or(self.stage)
    }

    pub(super) fn was_done_box(&self) -> bool {
        self.reason == Some(Reason::Ticked) && self.stage_of_line() == Stage::Done
    }

    /// Keeps what the user did to a card that has to go, because this one has
    /// its id now.
    fn take_over(&mut self, other: Card) {
        if other.is_renamed() && !self.is_renamed() {
            self.remember_words();
            self.title = other.title;
            self.note = other.note;
        }
        let added = other.more.labels.map_or_else(Vec::new, |edit| edit.added);
        if !added.is_empty() {
            self.set_labels(&[self.labels.clone(), added].concat());
        }
        self.more.weight = self.more.weight.or(other.more.weight);
        for claim in other.more.claims {
            self.claim(claim);
        }
    }
}

impl Board {
    /// Gives each card the id that its line has now, if nothing but the marks
    /// changed. Call it before `leave` and `merge`: they take a card without a
    /// finding for one that is gone.
    ///
    /// Of lines with the same words, nobody knows for certain which one is which.
    /// That is good enough for what the user keeps beside them, but whatever
    /// writes into a file goes by [`super::lines::SeenLine`].
    pub fn recognise(&mut self, findings: &[Finding], branches: &Branches) {
        let is_switch = self.more.branch != branches.current;
        let names = self.names_now();
        let has_id = |id: &str| findings.iter().any(|one| one.id == id);
        for task in &mut self.more.away {
            // A whole file has no words, and its id only changes with its name.
            task.is_back = task.words.is_empty() && has_id(&task.id);
        }
        let mut moved = self.whole_files(&names);
        let mut unclear = Moved::new();
        let mut back: Vec<(usize, String)> = Vec::new();
        let mut lost: Vec<String> = Vec::new();
        let mut heirs: Vec<(String, String)> = Vec::new();
        for mut group in self.groups(findings, &names).into_values() {
            let had_cards = !group.cards.is_empty();
            let has_one_tick = group.has_one_tick();
            let mut home = Vec::new();
            if is_switch {
                home = group.take_back(branches);
            }
            let is_simple = home.is_empty() && group.is_simple();
            group.leave_out_old_ticks();
            let pairs = if is_switch && !is_simple {
                let home = home.iter().map(|(at, _)| &self.more.away[*at]);
                group.on_both(&home.collect::<Vec<_>>(), has_one_tick)
            } else {
                group.pairs()
            };
            back.extend(home);
            if !group.is_certain(&pairs) {
                let ids = group.cards.iter().map(|card| card.id.clone());
                unclear.extend(ids.map(|id| (id, None)));
            }
            let ids = |(card, line): &(usize, usize)| {
                let (card, line) = (group.cards[*card], group.lines[*line]);
                (card.id.clone(), line.id.clone())
            };
            let new: Vec<(String, String)> = pairs.iter().map(ids).collect();
            if self.more.branch.is_none() {
                heirs.extend(group.heir(&pairs));
            }
            group.leave_out(&pairs);
            lost.extend(group.cards.iter().map(|card| card.id.clone()));
            moved.extend(new);
            back.extend(group.take_back(branches));
            if !had_cards {
                back.extend(group.with_another_mark(branches));
            }
        }
        for (at, id) in back {
            let task = &mut self.more.away[at];
            (task.id, task.is_back) = (id, true);
        }
        for (gone, heir) in heirs {
            let at = self.cards.iter().position(|card| card.id == gone);
            let gone = at.map(|at| self.cards.remove(at));
            let heir = self.cards.iter_mut().find(|card| card.id == heir);
            if let (Some(gone), Some(heir)) = (gone, heir) {
                heir.take_over(gone);
            }
        }
        // Another line has their id now, and must not get what is on them.
        for id in lost.into_iter().filter(|id| has_id(id)) {
            self.give_up(&id, &moved, branches);
            unclear.insert(id, None);
        }
        moved.retain(|old, new| old != new);
        self.more.numbering.step(unclear);
        self.renumber(&moved);
    }

    /// Takes a card away that has no line any more. If its line is on another
    /// branch, it is remembered with it. Otherwise the card that has its id now
    /// takes over, or it goes on with that line itself.
    fn give_up(&mut self, id: &str, moved: &BTreeMap<String, String>, branches: &Branches) {
        let Some(at) = self.cards.iter().position(|card| card.id == id) else {
            return;
        };
        // Boards of older versions do not say on which branch they were read, and
        // there is none in the middle of a rebase. That is no other branch.
        let is_known = self.more.branch.is_some() || self.cards[at].more.branch.is_some();
        let card = self.cards.remove(at);
        if is_known && self.put_away(&card, branches) {
            return;
        }
        let next = moved.iter().find(|(_, new)| *new == id);
        let next = next.and_then(|(old, _)| self.cards.iter_mut().find(|one| one.id == *old));
        match next {
            Some(next) => next.take_over(card),
            None => self.cards.insert(at, card),
        }
    }

    /// The new ids of the cards that stand for a whole file, or for its old
    /// ticks, if the file has another name now. Two files that became one leave
    /// only one of each.
    fn whole_files(&self, names: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut moved = BTreeMap::new();
        let mut taken = BTreeSet::new();
        for card in &self.cards {
            let name = card.file.as_ref().and_then(|file| names.get(&file.path));
            let new = name.and_then(|name| card.whole_id(name));
            if let Some(new) = new.filter(|new| taken.insert(new.clone())) {
                moved.insert(card.id.clone(), new);
            }
        }
        moved
    }

    /// `names` leads from the files that were renamed to what they are called now.
    fn groups<'a>(
        &'a self,
        findings: &'a [Finding],
        names: &BTreeMap<String, String>,
    ) -> BTreeMap<String, Group<'a>> {
        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        // The same lines with the old names of their files. A task on another
        // branch does not say its words, so nobody can put a new name to them.
        let mut former: BTreeMap<String, String> = BTreeMap::new();
        for finding in findings {
            let file = finding.file.as_ref();
            if let Some(file) = file.filter(|file| file.line.is_some()) {
                let words_in = |path: &str| words(path, &finding.title, &finding.note);
                let words = words_in(&file.path);
                let old = names.iter().filter(|(_, new)| **new == file.path);
                former.extend(old.map(|(old, _)| (words_in(old), words.clone())));
                groups.entry(words).or_default().lines.push(finding);
            }
        }
        for card in &self.cards {
            let Some(file) = &card.file else { continue };
            let path = names.get(&file.path).unwrap_or(&file.path);
            if let Some(words) = card.line_words_in(path) {
                groups.entry(words).or_default().cards.push(card);
            }
            for tick in &card.more.finished {
                let words = words(path, &tick.title, &tick.note);
                groups.entry(words).or_default().ticks += 1;
            }
        }
        for (at, task) in self.more.away.iter().enumerate() {
            let words = former.get(&task.words).unwrap_or(&task.words);
            let group = groups.entry(words.clone()).or_default();
            group.away.push((at, task));
        }
        for group in groups.values_mut() {
            group.cards.sort_by_key(|card| line_of(card.file.as_ref()));
        }
        groups
    }

    /// Changes ids everywhere on the board. `moved` leads from the old ones to
    /// the new ones. One card can get the old id of another one, so all of them
    /// change at once.
    pub fn renumber(&mut self, moved: &BTreeMap<String, String>) {
        let own = moved.iter().filter(|(old, _)| self.card(old).is_some());
        let own: Vec<(&String, &String)> = own.filter(|(old, new)| old != new).collect();
        let mut step: Moved = Moved::new();
        for (old, new) in own {
            step.insert(old.clone(), Some(new.clone()));
            let mut cards = self.cards.iter();
            let Some(at) = cards.position(|card| card.id == *new && !moved.contains_key(new))
            else {
                continue;
            };
            let gone = self.cards.remove(at);
            step.insert(gone.id.clone(), None);
            if let Some(card) = self.cards.iter_mut().find(|card| card.id == *old) {
                card.take_over(gone);
            }
        }
        let more = &mut self.more;
        change_ids(&mut self.cards, moved, |card| &mut card.id);
        change_ids(&mut more.mine, moved, |id| id);
        if let Some(list) = &mut more.suggested {
            change_ids(&mut list.cards, moved, |one| &mut one.id);
        }
        more.numbering.step(step);
    }
}

/// An id that another entry gets now belonged to something that is gone, so its
/// entry leaves the list.
fn change_ids<T>(
    list: &mut Vec<T>,
    moved: &BTreeMap<String, String>,
    id: impl Fn(&mut T) -> &mut String,
) {
    let new = list.iter_mut().filter_map(|one| moved.get(&*id(one)));
    let new: BTreeSet<&String> = new.collect();
    list.retain_mut(|one| {
        let id = id(one);
        moved.contains_key(&*id) || !new.contains(&*id)
    });
    for id in list.iter_mut().map(id) {
        if let Some(new) = moved.get(&*id) {
            id.clone_from(new);
        }
    }
}

fn line_of(file: Option<&Paper>) -> usize {
    file.and_then(|file| file.line).unwrap_or_default()
}

mod group;
#[cfg(test)]
mod older;
#[cfg(test)]
mod settings;
#[cfg(test)]
mod tests;
