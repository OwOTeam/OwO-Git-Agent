//! Recognises the card of a line after somebody changed its marks.
//!
//! The id of a card comes from the words of its line, and the marks are among
//! them. Boards are saved with these ids, so the way they are worked out has to
//! stay as it is. So `[WIP] Export` has another id than `Export`, and the card
//! takes it over here, before the findings of a scan are merged.

use std::collections::{BTreeMap, BTreeSet};

use super::away::Away;
use super::numbering::Moved;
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

    /// Whether its line had the marks of this one. A tick hides what they say
    /// about the column.
    fn had_marks_of(&self, line: &Finding) -> bool {
        let edit = self.more.labels.as_ref();
        let labels = edit.map_or(&self.labels, |edit| &edit.found);
        let is_ticked = [self.reason, line.reason].contains(&Some(Reason::Ticked));
        *labels == line.labels
            && self.more.marked == line.weight
            && (is_ticked || self.stage_of_line() == line.stage)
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
    pub fn recognise(&mut self, findings: &[Finding]) {
        let groups = self.groups(findings);
        let unclear = groups.values().flat_map(|group| group.unclear());
        let unclear: Moved = unclear.map(|id| (id.to_owned(), None)).collect();
        let pairs = groups.values().flat_map(|group| group.pairs());
        // A task from another branch does not take the line of a card.
        let is_free = |old: &str, new: &str| self.card(old).is_some() || self.card(new).is_none();
        let moved = pairs.filter(|(old, new)| old != new && is_free(old, new));
        let moved = moved.map(|(old, new)| (old.to_owned(), new.to_owned()));
        let moved = moved.collect();
        self.more.numbering.step(unclear);
        self.renumber(&moved);
    }

    /// What a card stands for in these findings, which can be newer than the
    /// board. `None` if it is gone, or if it is not certain which line it is.
    pub fn finding_of<'a>(&self, card: &str, findings: &'a [Finding]) -> Option<&'a Finding> {
        let mut id = card;
        let words = self.card(card)?.line_words();
        let groups = words.map(|words| (self.groups(findings), words));
        let group = groups.and_then(|(mut groups, words)| groups.remove(&words));
        let pairs = match &group {
            Some(group) if !group.fits() => return None,
            Some(group) => group.pairs(),
            None => Vec::new(),
        };
        if let Some((_, new)) = pairs.into_iter().find(|(old, _)| *old == card) {
            id = new;
        }
        findings.iter().find(|finding| finding.id == id)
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

impl<'a> Group<'a> {
    fn fits(&self) -> bool {
        self.cards.len() == self.lines.len()
    }

    /// The ids of cards if nobody can say any more which of the lines they mean.
    fn unclear(&self) -> Vec<&'a str> {
        if self.fits() || self.lines.is_empty() {
            return Vec::new();
        }
        self.cards.iter().map(|card| &card.id[..]).collect()
    }

    /// The old and the new id of each line that is certainly the same. If it is
    /// not clear which one belongs to which card, there are none.
    fn pairs(&self) -> Vec<(&'a str, &'a str)> {
        let mut lost = self.cards.clone();
        lost.retain(|card| self.lines.iter().all(|line| line.id != card.id));
        let mut new = self.lines.clone();
        new.retain(|line| self.cards.iter().all(|card| card.id != line.id));
        if lost.is_empty() {
            return self.task_with_another_mark(new).into_iter().collect();
        }
        if !self.fits() {
            return Vec::new();
        }
        // Of two lines `Test`, the second one gets the id of the first as soon as
        // that is `[WIP] Test`. So they are compared in their order, unless more
        // lines had to be others then than cards are missing: somebody moved them.
        let in_order = self.cards.iter().zip(&self.lines);
        let others = in_order
            .clone()
            .filter(|(card, line)| card.id != line.id && !card.had_marks_of(line));
        let pairs: Vec<(&&Card, &&Finding)> = match others.count() <= lost.len() {
            true => in_order.collect(),
            false => lost.iter().zip(&new).collect(),
        };
        let ids = pairs.into_iter().map(|(card, line)| (*card, *line));
        ids.map(|(card, line)| (&card.id[..], &line.id[..]))
            .collect()
    }

    /// The only task of another branch, and the only line that can be it. A task
    /// that was open is rather an open line than one that was ticked long ago.
    fn task_with_another_mark(&self, mut new: Vec<&'a Finding>) -> Option<(&'a str, &'a str)> {
        let [task] = self.away[..] else { return None };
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
