//! Recognises a list or a plan that got another name or another folder. The ids
//! of its cards come from the path, so each of its lines would be a new one, and
//! what the user did to the old cards would be gone.
//!
//! Only a file that is gone was renamed, and only if a new one says the same. As
//! long as both of them are there, it is a copy, and the cards stay where they
//! are.

use std::collections::{BTreeMap, BTreeSet};

use super::finished::id_of_ticks;
use super::paper::id_of_file;
use super::{Board, Card, Finding, Listed};

/// What a file says, as far as its cards know it.
#[derive(Default)]
struct Said {
    /// Stands for the whole text.
    stamp: Option<String>,
    is_plan: bool,
    /// The boxes without their marks. Of a plan, those that are open.
    lines: BTreeSet<String>,
}

fn said<'a>(cards: impl Iterator<Item = &'a Card>) -> BTreeMap<String, Said> {
    let mut files: BTreeMap<String, Said> = BTreeMap::new();
    for card in cards {
        let Some(file) = &card.file else { continue };
        let said = files.entry(file.path.clone()).or_default();
        if let Some(seen) = &card.more.seen {
            said.stamp = Some(seen.file.clone());
        }
        let ticks = &card.more.finished;
        if card.is_line() {
            let (title, note) = card.read_words();
            said.lines.insert(format!("{title}\n{note}"));
        } else if ticks.is_empty() {
            said.is_plan = true;
            said.lines.extend(card.open_steps.iter().cloned());
        }
        let ticks = ticks.iter();
        let ticks = ticks.map(|tick| format!("{}\n{}", tick.title, tick.note));
        said.lines.extend(ticks);
    }
    files
}

impl Said {
    /// Whether it is the same text, and how many lines both have. `None` if they
    /// have too little in common for one file with two names.
    fn likeness(&self, other: &Said) -> Option<(bool, usize)> {
        if self.is_plan != other.is_plan {
            return None;
        }
        let common = self.lines.intersection(&other.lines).count();
        if self.stamp.is_some() && self.stamp == other.stamp {
            return Some((true, common));
        }
        let (own, others) = (self.lines.len(), other.lines.len());
        // Every line of a list is compared again by itself, so lines can have been
        // added or taken out on the way. A plan has one card for everything.
        let all = match self.is_plan {
            true => own.max(others),
            false => own.min(others),
        };
        (common > 0 && common * 2 >= all).then_some((false, common))
    }
}

impl Card {
    /// The id that it has in a file of another name, if it stands for all of the
    /// file or for its old ticks.
    pub(super) fn whole_id(&self, path: &str) -> Option<String> {
        self.file.as_ref().filter(|file| file.line.is_none())?;
        Some(match self.more.finished.is_empty() {
            true => id_of_file(path),
            false => id_of_ticks(path),
        })
    }
}

impl Board {
    /// Files with cards that are not among those of a new reading.
    pub fn missing_files(&self, shelf: &[Listed]) -> Vec<String> {
        let paths = self.cards.iter().filter_map(|card| card.file.as_ref());
        let paths: BTreeSet<&String> = paths.map(|file| &file.path).collect();
        let is_there = |path: &str| shelf.iter().any(|file| file.path == path);
        let missing = paths.into_iter().filter(|path| !is_there(path));
        missing.cloned().collect()
    }

    /// The new names of files, by the old ones. `gone` are files with cards that
    /// nobody finds on the disk any more, and `new` is what those files say that
    /// were not there at the last reading. If two of them fit equally well, it is
    /// neither.
    pub fn find_renamed(&self, gone: &[String], new: &[Finding]) -> BTreeMap<String, String> {
        let old = said(self.cards.iter());
        let new: Vec<Card> = new.iter().cloned().map(Card::found).collect();
        let new = said(new.iter());
        let name_now = |path: &String| {
            let own = old.get(path)?;
            let like = new.iter();
            let like = like.filter_map(|(path, said)| Some((own.likeness(said)?, path)));
            let like: Vec<_> = like.collect();
            let best = like.iter().map(|(likeness, _)| *likeness).max()?;
            let mut like = like.into_iter().filter(|(likeness, _)| *likeness == best);
            let (_, name) = like.next()?;
            like.next().is_none().then(|| (path.clone(), name.clone()))
        };
        gone.iter().filter_map(name_now).collect()
    }

    /// Call it before `recognise`, which goes by it. What was renamed earlier is
    /// remembered as long as a task waits on another branch, because its line can
    /// come here with a merge, and then it is in the file with the new name.
    pub fn follow_files(&mut self, renamed: &BTreeMap<String, String>) {
        let away = &self.more.away;
        let names = &mut self.beyond.renamed;
        names.retain(|old, _| away.iter().any(|task| task.path == *old));
        for (old, new) in renamed {
            for name in names.values_mut().filter(|name| *name == old) {
                name.clone_from(new);
            }
            names.insert(old.clone(), new.clone());
        }
        // On another branch, it still has its old name.
        names.retain(|old, new| old != new && !renamed.values().any(|name| name == old));
    }

    /// The same names, without those that are files again.
    pub(super) fn names_now(&self) -> BTreeMap<String, String> {
        let is_there = |path: &str| self.shelf.iter().any(|file| file.path == path);
        let names = self.beyond.renamed.iter();
        let names = names.filter(|(old, new)| !is_there(old) && is_there(new));
        names.map(|(old, new)| (old.clone(), new.clone())).collect()
    }
}

#[cfg(test)]
mod tests;
