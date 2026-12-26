//! Recognises the card of a line after somebody changed its marks.
//!
//! The id of a card comes from the words of its line, and the marks are among
//! them. Boards are saved with these ids, so the way they are worked out has to
//! stay as it is. So `[WIP] Export` has another id than `Export`, and the card
//! takes it over here, before the findings of a scan are merged.

use std::collections::{BTreeMap, BTreeSet};

use super::away::Away;
use super::lines::SeenLine;
use super::numbering::Moved;
use super::paper::tick_box;
use super::{Board, Card, Finding, Paper, Reason, Stage};
use crate::diff::fingerprint;

/// Stands for the words of a line without its marks.
fn words(file: &Paper, title: &str, note: &str) -> String {
    fingerprint(format!("{}\n{title}\n{note}", file.path).as_bytes())
}

/// Everything in one file that has the same words.
#[derive(Default)]
struct Group<'a> {
    cards: Vec<&'a Card>,
    /// Tasks that were only on another branch until now.
    away: Vec<&'a Away>,
    /// How many of them are among the old ticks that share a card.
    ticks: usize,
    /// In the order of the file.
    lines: Vec<&'a Finding>,
}

impl Card {
    /// Whether it stands for one line of a file.
    pub(super) fn is_line(&self) -> bool {
        self.file.as_ref().is_some_and(|file| file.line.is_some())
    }

    /// The words of its line, also if the user gave the card others.
    pub(super) fn line_words(&self) -> Option<String> {
        let file = self.file.as_ref().filter(|_| self.is_line())?;
        Some(match &self.more.given {
            Some(given) => words(file, &given.title, &given.note),
            None => words(file, &self.title, &self.note),
        })
    }

    /// Where its line put it at the last scan.
    pub(super) fn stage_of_line(&self) -> Stage {
        self.found_stage.unwrap_or(self.stage)
    }

    fn was_done_box(&self) -> bool {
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
    pub fn recognise(&mut self, findings: &[Finding]) {
        let mut moved = BTreeMap::new();
        let mut unclear = Moved::new();
        let mut gone: Vec<String> = Vec::new();
        for group in self.groups(findings).values() {
            let (pairs, is_certain) = group.pairs();
            let ids = |card: &&Card| card.id.clone();
            if !is_certain {
                unclear.extend(group.cards.iter().map(ids).map(|id| (id, None)));
            }
            // One line was taken out, and another one has its id now.
            let has_line = |card: &&&Card| pairs.iter().any(|(old, _)| *old == card.id);
            let is_taken = |card: &&&Card| pairs.iter().any(|(_, new)| *new == card.id);
            let lost = group.cards.iter().filter(|card| !has_line(card));
            gone.extend(lost.filter(is_taken).map(ids));
            let new = pairs.iter().filter(|(old, new)| old != new);
            moved.extend(new.map(|(old, new)| ((*old).to_owned(), (*new).to_owned())));
        }
        self.cards.retain(|card| !gone.contains(&card.id));
        // A task from another branch does not take the line of a card.
        moved.retain(|old, new| self.card(old).is_some() || self.card(new).is_none());
        self.more.numbering.step(unclear);
        self.renumber(&moved);
    }

    fn groups<'a>(&'a self, findings: &'a [Finding]) -> BTreeMap<String, Group<'a>> {
        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        for finding in findings {
            let file = finding.file.as_ref();
            if let Some(file) = file.filter(|file| file.line.is_some()) {
                let words = words(file, &finding.title, &finding.note);
                groups.entry(words).or_default().lines.push(finding);
            }
        }
        for card in &self.cards {
            if let Some(words) = card.line_words() {
                groups.entry(words).or_default().cards.push(card);
            }
            let Some(file) = &card.file else { continue };
            for tick in &card.more.finished {
                let words = words(file, &tick.title, &tick.note);
                groups.entry(words).or_default().ticks += 1;
            }
        }
        for task in &self.more.away {
            let group = groups.entry(task.words.clone()).or_default();
            group.away.push(task);
        }
        for group in groups.values_mut() {
            group.cards.sort_by_key(|card| line_of(card.file.as_ref()));
            group.leave_out_tasks_that_are_back();
            group.leave_out_old_ticks();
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
        change_ids(&mut more.away, moved, |task| &mut task.id);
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

/// What a line says behind its box.
fn marks_of(seen: &Option<SeenLine>) -> Option<&str> {
    let text = seen.as_ref()?.text.trim();
    Some(tick_box(text).map_or(text, |(_, words)| words.trim()))
}

impl<'a> Group<'a> {
    /// The old and the new id of each line, and whether that is certain.
    fn pairs(&self) -> (Vec<(&'a str, &'a str)>, bool) {
        if self.cards.is_empty() {
            return (self.task_with_another_mark().into_iter().collect(), true);
        }
        let ids = |(card, line): (&&'a Card, &&'a Finding)| (&card.id[..], &line.id[..]);
        if self.cards.len() == self.lines.len() {
            // Of two lines `Test`, the second one gets the id of the first as
            // soon as that is `[WIP] Test`, so only their order can tell.
            let in_order = self.cards.iter().zip(&self.lines);
            let marks = in_order.clone();
            let marks = marks.map(|(card, line)| (marks_of(&card.more.seen), marks_of(&line.seen)));
            let (old, mut new): (Vec<_>, Vec<_>) = marks.unzip();
            let changed = old.iter().zip(&new).filter(|(old, new)| old != new).count();
            let mut same = 0;
            for marks in &old {
                if let Some(at) = new.iter().position(|other| other == marks) {
                    new.swap_remove(at);
                    same += 1;
                }
            }
            // If fewer lines had to change in another order, somebody may have
            // moved them.
            return (in_order.map(ids).collect(), changed + same == old.len());
        }
        // Some are gone, or there are new ones. What still says the same stays.
        let text = |seen: &Option<SeenLine>| seen.as_ref().map(|seen| seen.text.clone());
        let is_one = |line: &&&Finding| {
            let own = text(&line.seen);
            let lines = self.lines.iter().filter(|line| text(&line.seen) == own);
            let cards = self
                .cards
                .iter()
                .filter(|card| text(&card.more.seen) == own);
            own.is_some() && lines.count() == 1 && cards.count() == 1
        };
        let pairs = self.lines.iter().filter(is_one).filter_map(|line| {
            let own = text(&line.seen);
            let mut cards = self.cards.iter();
            let card = cards.find(|card| text(&card.more.seen) == own)?;
            Some(ids((card, line)))
        });
        (pairs.collect(), self.lines.is_empty())
    }

    /// The only task of another branch, and the only line that can be it. A task
    /// that was open is rather an open line than one that was ticked long ago.
    fn task_with_another_mark(&self) -> Option<(&'a str, &'a str)> {
        let [task] = self.away[..] else { return None };
        let mut new = self.lines.clone();
        if task.found != Stage::Done && new.iter().any(|line| !line.is_done_box()) {
            new.retain(|line| !line.is_done_box());
        }
        let [line] = new[..] else { return None };
        Some((&task.id, &line.id))
    }

    /// Tasks that come back with their branch have their lines already.
    fn leave_out_tasks_that_are_back(&mut self) {
        let away = std::mem::take(&mut self.away);
        let is_here = |task: &&Away| {
            let mut lines = self.lines.iter();
            let line = lines.find(|line| line.id == task.id);
            line.is_some_and(|line| task.found == Stage::Done || !line.is_done_box())
        };
        let (back, away): (Vec<&Away>, Vec<&Away>) = away.into_iter().partition(is_here);
        self.away = away;
        self.lines
            .retain(|line| back.iter().all(|task| task.id != line.id));
    }

    /// Old ticks share a card, and nothing on it is from the user. So their lines
    /// are no places for a card that was open, unless there are more ticks than
    /// before. Which ones are the new ones hardly matters, as they say the same.
    fn leave_out_old_ticks(&mut self) {
        if self.ticks == 0 {
            return;
        }
        let done: Vec<&Card> = self.cards.clone();
        let done: Vec<&Card> = done
            .into_iter()
            .filter(|card| card.was_done_box())
            .collect();
        let mut ticked = self.lines.clone();
        ticked.retain(|line| line.is_done_box());
        let more = ticked.len().saturating_sub(self.ticks);
        let places = more.max(done.len().min(ticked.len()));
        ticked.sort_by_key(|line| {
            let own = done.iter().any(|card| card.id == line.id);
            let at = line_of(line.file.as_ref());
            let far = self.cards.iter();
            let far = far.map(|card| line_of(card.file.as_ref()).abs_diff(at));
            (!own, far.min())
        });
        let old = ticked.split_off(places);
        self.lines
            .retain(|line| old.iter().all(|other| other.id != line.id));
    }
}

#[cfg(test)]
mod tests;
