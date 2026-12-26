//! Which of the lines with the same words is which, after a file has changed or
//! another branch was checked out.

use super::super::away::{Away, Branches};
use super::super::lines::SeenLine;
use super::super::paper::tick_box;
use super::super::{Card, Finding, Stage};
use super::line_of;

/// Everything in one file that has the same words.
#[derive(Default)]
pub(super) struct Group<'a> {
    /// In the order of the file.
    pub(super) cards: Vec<&'a Card>,
    /// Tasks that were only on another branch until now, and their places in
    /// the list of the board.
    pub(super) away: Vec<(usize, &'a Away)>,
    /// How many of them are among the old ticks that share a card.
    pub(super) ticks: usize,
    /// In the order of the file.
    pub(super) lines: Vec<&'a Finding>,
}

/// Which line a card has now, by their places in a group.
pub(super) type Pairs = Vec<(usize, usize)>;

/// What a line says behind its box.
fn marks_of(seen: &SeenLine) -> &str {
    let text = seen.text.trim();
    tick_box(text).map_or(text, |(_, words)| words.trim())
}

/// Whether nothing about the line of a card has changed.
fn is_as_before(card: &Card, line: &Finding) -> bool {
    let text = |seen: &Option<SeenLine>| seen.as_ref().map(|seen| seen.text.clone());
    match text(&card.more.seen) {
        Some(before) => text(&line.seen) == Some(before),
        // Older boards do not know what the line said.
        None => card.id == line.id,
    }
}

/// The same, whether it is ticked or not.
fn has_same_marks(card: &Card, line: &Finding) -> bool {
    match (&card.more.seen, &line.seen) {
        (Some(before), Some(now)) => marks_of(before) == marks_of(now),
        _ => card.id == line.id,
    }
}

impl<'a> Group<'a> {
    /// One line here and one on the other branch, so they are the same one,
    /// whatever their marks are. With more of them, nobody can say which one of
    /// this branch is which one of the other.
    pub(super) fn is_simple(&self) -> bool {
        (self.cards.len(), self.lines.len(), self.ticks) == (1, 1, 0)
    }

    /// Whether both branches have one tick. Which lines the old ticks were that
    /// share a card, nobody knows, so with more of them each branch has its own.
    pub(super) fn has_one_tick(&self) -> bool {
        let cards = self.cards.iter().filter(|card| card.was_done_box());
        let lines = self.lines.iter().filter(|line| line.is_done_box());
        (cards.count() + self.ticks, lines.count()) == (1, 1)
    }

    /// The lines that both branches have. Of lines that say the very same, all
    /// or none go along: what goes to one of three would go to another one on
    /// the way back. `home` are the tasks that wait on this branch.
    pub(super) fn on_both(&self, home: &[&Away], has_one_tick: bool) -> Pairs {
        let mut pairs = Pairs::new();
        for (at, line) in self.lines.iter().enumerate() {
            let text = |line: &Finding| line.seen.as_ref().map(|seen| seen.text.clone());
            let own = text(line);
            let is_like = |other: &&&Finding| text(other) == own;
            let place = self.lines[..at].iter().filter(is_like).count();
            let lines = self.lines.iter().filter(is_like).count();
            let cards = 0..self.cards.len();
            let cards: Vec<usize> = cards
                .filter(|card| is_as_before(self.cards[*card], line))
                .collect();
            let is_free = home.iter().all(|task| !task.is_line(line));
            if cards.len() == lines && is_free && (has_one_tick || !line.is_done_box()) {
                pairs.push((cards[place], at));
            }
        }
        pairs
    }

    /// Lines that say the same as before come first, wherever they are now, and
    /// what is left goes by its order.
    pub(super) fn pairs(&self) -> Pairs {
        let mut pairs = Pairs::new();
        let mut cards: Vec<usize> = (0..self.cards.len()).collect();
        let is_as_many = self.cards.len() == self.lines.len();
        for fits in [is_as_before, has_same_marks] {
            // Of two lines `Test`, the first one can be `[WIP] Test` now. Then
            // the second one is still the second one.
            if is_as_many {
                for at in 0..self.cards.len() {
                    let is_free = pairs.iter().all(|(card, line)| *card != at && *line != at);
                    if is_free && fits(self.cards[at], self.lines[at]) {
                        pairs.push((at, at));
                    }
                }
            }
            // If there are fewer of them, those with something of the user stay.
            cards.sort_by_key(|at| !self.cards[*at].is_kept());
            for at in &cards {
                if pairs.iter().any(|(card, _)| card == at) {
                    continue;
                }
                let is_free = |line: &usize| pairs.iter().all(|(_, other)| other != line);
                let mut lines = (0..self.lines.len()).filter(is_free);
                if let Some(line) = lines.find(|line| fits(self.cards[*at], self.lines[*line])) {
                    pairs.push((*at, line));
                }
            }
        }
        let is_left = |at: &usize| pairs.iter().all(|(card, _)| card != at);
        let left: Vec<usize> = (0..self.cards.len()).filter(is_left).collect();
        let is_new = |at: &usize| pairs.iter().all(|(_, line)| line != at);
        let new: Vec<usize> = (0..self.lines.len()).filter(is_new).collect();
        if left.len() == new.len() {
            pairs.extend(left.into_iter().zip(new));
        }
        pairs
    }

    /// Whether the marks and the order say the same about every card.
    pub(super) fn is_certain(&self, pairs: &Pairs) -> bool {
        let is_as_many = self.cards.len() == self.lines.len();
        let in_order = pairs.len() == self.cards.len() && pairs.iter().all(|(a, b)| a == b);
        self.lines.is_empty() || (is_as_many && in_order)
    }

    pub(super) fn leave_out(&mut self, pairs: &Pairs) {
        let mut at = 0..;
        self.cards.retain(|_| {
            at.next()
                .is_some_and(|at| pairs.iter().all(|(card, _)| *card != at))
        });
        let mut at = 0..;
        self.lines.retain(|_| {
            at.next()
                .is_some_and(|at| pairs.iter().all(|(_, line)| *line != at))
        });
    }

    /// Of two lines with the same words, one is left. In the middle of a rebase
    /// they were the two sides of a conflict, so what the user gave to the one
    /// that is gone belongs to the other one now. Leads from the first card to
    /// the second one, if that has nothing of its own.
    pub(super) fn heir(&self, pairs: &Pairs) -> Option<(String, String)> {
        let ([(stays, 0)], 2, 1, 0) = (&pairs[..], self.cards.len(), self.lines.len(), self.ticks)
        else {
            return None;
        };
        let (gone, stays) = (self.cards[1 - stays], self.cards[*stays]);
        (gone.is_kept() && !stays.is_kept()).then(|| (gone.id.clone(), stays.id.clone()))
    }

    /// Tasks whose lines are here say the same as when they were seen last. On
    /// their own branch, they go before a card that comes from another one.
    pub(super) fn take_back(&mut self, branches: &Branches) -> Vec<(usize, String)> {
        let mut back = Vec::new();
        for by_id in [true, false] {
            for (at, task) in std::mem::take(&mut self.away) {
                let is_home = task.branch.is_some() && task.branch == branches.current;
                let is_it = |line: &&Finding| {
                    if task.raw.is_empty() {
                        // Older boards only know the id.
                        let is_open = task.found != Stage::Done;
                        return line.id == task.id && !(is_open && line.is_done_box());
                    }
                    task.is_line(line) && (!by_id || line.id == task.id)
                };
                let taken = self.cards.iter().filter(|card| task.is_line_of(card));
                let there = self.lines.iter().filter(|line| task.is_line(line));
                let is_free = task.raw.is_empty() || is_home || there.count() > taken.count();
                match self.lines.iter().position(|line| is_free && is_it(line)) {
                    Some(line) => back.push((at, self.lines.remove(line).id.clone())),
                    None => self.away.push((at, task)),
                }
            }
        }
        back
    }

    /// The only task of this branch, and the only line that can be it. A task
    /// that was open is rather an open line than one that was ticked long ago.
    pub(super) fn with_another_mark(&self, branches: &Branches) -> Option<(usize, String)> {
        let [(at, task)] = self.away[..] else {
            return None;
        };
        if task.branch.is_some() && task.branch != branches.current {
            return None;
        }
        let mut new = self.lines.clone();
        if task.found != Stage::Done && new.iter().any(|line| !line.is_done_box()) {
            new.retain(|line| !line.is_done_box());
        }
        let [line] = new[..] else { return None };
        Some((at, line.id.clone()))
    }

    /// Old ticks share a card, and nothing on it is from the user. So their lines
    /// are no places for other cards, unless there are more ticks than before.
    /// Which ones are the new ones hardly matters, as they say the same.
    pub(super) fn leave_out_old_ticks(&mut self) {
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
        // A card of its own keeps its line.
        let mut left = ticked.clone();
        for card in &done {
            if let Some(at) = left.iter().position(|line| is_as_before(card, line)) {
                left.remove(at);
            }
        }
        let own = ticked.len() - left.len();
        let places = own.max(ticked.len().saturating_sub(self.ticks));
        ticked.sort_by_key(|line| {
            let is_same = done.iter().any(|card| is_as_before(card, line));
            let has_id = done.iter().any(|card| card.id == line.id);
            let at = line_of(line.file.as_ref());
            let far = self.cards.iter();
            let far = far.map(|card| line_of(card.file.as_ref()).abs_diff(at));
            (!is_same, !has_id, far.min())
        });
        let old = ticked.split_off(places);
        self.lines
            .retain(|line| old.iter().all(|other| other.id != line.id));
    }
}
