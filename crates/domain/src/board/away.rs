//! Cards of lines that are only on another branch. The file is not there now, or
//! it is without them, so they have no card. Without a word about them, the user
//! would think that they are lost, and what the user did to them would be. See
//! ADR-0035.

use serde::{Deserialize, Serialize};

use super::claim::Claim;
use super::labels::LabelEdit;
use super::lines::{SeenLine, stamp};
use super::more::is_default;
use super::{Board, Card, Entry, Finding, Origin, Reason, Stage};

/// So many are remembered. The oldest ones go first.
const MOST: usize = 300;

/// What the user decided about such a line. Its words are only in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Away {
    pub id: String,
    pub path: String,
    /// Where it was seen last. `None` if the board does not know that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// This program did not write it, but the user changed its card.
    #[serde(default, skip_serializing_if = "is_default")]
    pub by_hand: bool,
    pub stage: Stage,
    /// Where its line puts it. If that is different later, the line counts.
    pub found: Stage,
    #[serde(default, skip_serializing_if = "is_default")]
    pub unsorted: bool,
    /// A fingerprint of the words, in case its line gets another mark there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// A fingerprint of the whole line with its box and its marks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raw: String,
    /// Its line was found in the scan that goes on. `id` is the new one then.
    #[serde(skip)]
    pub is_back: bool,
    /// The title and the description, if the user wrote others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<LabelEdit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<Claim>,
}

/// The branches of a project on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Branches {
    /// `None` if no branch is checked out.
    pub current: Option<String>,
    pub all: Vec<String>,
}

impl Branches {
    /// On its own branch, a missing line was taken out by somebody.
    fn is_elsewhere(&self, branch: &String) -> bool {
        self.current.as_ref() != Some(branch) && self.all.contains(branch)
    }
}

/// Stands for a line as it is in its file. Its words are nobody's business here.
fn raw(seen: &Option<SeenLine>) -> String {
    let text = seen.as_ref().map(|seen| stamp(&seen.text));
    text.unwrap_or_default()
}

impl Away {
    pub(super) fn is_line(&self, line: &Finding) -> bool {
        self.raw == raw(&line.seen)
    }

    pub(super) fn is_line_of(&self, card: &Card) -> bool {
        self.raw == raw(&card.more.seen)
    }

    /// Two branches can have different lines with the same id.
    pub(super) fn is_same(&self, id: &str, seen: &Option<SeenLine>) -> bool {
        self.id == id && self.raw == raw(seen)
    }
}

impl Card {
    fn away_on(&self, branch: Option<String>) -> Option<Away> {
        let own = Entry {
            title: self.title.clone(),
            note: self.note.clone(),
        };
        // A card of an older version can have words of the user without saying
        // so. Then they are kept as they are, and its id has to do.
        let is_old = self.is_line() && self.more.seen.is_none();
        let words = self.line_words().filter(|_| !is_old);
        let is_own = self.is_renamed() || (is_old && self.edited);
        Some(Away {
            id: self.id.clone(),
            path: self.file.as_ref()?.path.clone(),
            branch,
            by_hand: self.more.branch.is_none(),
            stage: self.stage,
            found: self.stage_of_line(),
            unsorted: self.unsorted,
            words: words.unwrap_or_default(),
            raw: raw(&self.more.seen),
            is_back: false,
            own: is_own.then_some(own),
            weight: self.more.weight,
            labels: self.more.labels.clone(),
            claims: self.more.claims.clone(),
        })
    }

    /// Only fills what the user has not decided about here.
    fn come_back(&mut self, task: Away, now: &str) {
        let own = task.own.filter(|_| !self.is_renamed());
        let is_put = !self.edited && self.stage == task.found;
        let place = match is_put {
            true => (task.stage, task.unsorted),
            false => (self.stage, self.unsorted),
        };
        if own.is_some() || place != (self.stage, self.unsorted) {
            let (title, note) = own.map_or_else(
                || (self.title.clone(), self.note.clone()),
                |own| (own.title, own.note),
            );
            self.change(&title, &note, place.0, now);
            self.unsorted = place.1;
        }
        self.more.weight = self.more.weight.or(task.weight);
        if self.more.labels.is_none() {
            self.more.labels = task.labels;
            let labels = std::mem::take(&mut self.labels);
            self.follow_labels(labels);
        }
        if self.more.claims.is_empty() {
            self.more.claims = task.claims;
        }
        if !task.by_hand && self.more.branch.is_none() {
            self.more.branch = task.branch;
        }
        // Otherwise it would join the old ticks of the file at the next scan.
        self.more.watched |= self.reason == Some(Reason::Ticked);
    }
}

impl Board {
    /// Remembers the cards of lines that are only on another branch: those that
    /// this program wrote, and those that the user changed. Call it before
    /// `merge`, which forgets every card that is not in the files.
    pub fn leave(&mut self, findings: &[Finding], branches: &Branches) {
        let found = |id: &str| findings.iter().any(|finding| finding.id == id);
        let cards = std::mem::take(&mut self.cards);
        for card in &cards {
            if card.origin == Origin::File && !found(&card.id) {
                self.put_away(card, branches);
            }
        }
        self.cards = cards;
        self.more.branch.clone_from(&branches.current);
        let old = self.more.away.len().saturating_sub(MOST);
        self.more.away.drain(..old);
    }

    /// Remembers one card, if there is anything to remember. `false` if its line
    /// was on this branch, so that somebody has taken it out.
    pub(super) fn put_away(&mut self, card: &Card, branches: &Branches) -> bool {
        let known = [&self.more.branch, &card.more.branch];
        let known: Vec<&String> = known.into_iter().flatten().collect();
        let at = known.iter().find(|branch| branches.is_elsewhere(branch));
        // Without any branch, nobody can say that the line was taken out.
        if at.is_none() && !known.is_empty() {
            return false;
        }
        let at = at.map(|branch| (*branch).clone());
        let is_worth_it = card.more.branch.is_some() || card.is_kept();
        if let Some(task) = card.away_on(at).filter(|_| is_worth_it) {
            // Another branch can have the same line with something else on it,
            // and one that comes back right now has got its new id already.
            let is_older = |other: &Away| !other.is_back && other.branch == task.branch;
            let is_same = |other: &Away| other.is_same(&card.id, &card.more.seen);
            let away = &mut self.more.away;
            away.retain(|other| !(is_older(other) && is_same(other)));
            away.push(task);
        }
        true
    }

    /// Puts cards back to where they were, now that their lines are there again.
    /// Call it after `merge`.
    pub fn come_back(&mut self, branches: &Branches, now: &str) {
        for mut task in std::mem::take(&mut self.more.away) {
            let is_back = std::mem::take(&mut task.is_back);
            let at = task.branch.as_ref();
            let mut cards = self.cards.iter_mut();
            match cards.find(|card| is_back && card.id == task.id) {
                Some(card) => card.come_back(task, now),
                None if at.is_none_or(|at| branches.is_elsewhere(at)) => self.more.away.push(task),
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
