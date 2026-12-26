//! Which card somebody means who has seen the board before its last reading.
//!
//! The words of a line do not tell that: of two lines `Tests`, the second one
//! has the id of the first as soon as that is `[WIP] Tests`, see `same.rs`. So
//! the board counts how often its cards got other ids, and whoever names a card
//! says which number it has seen.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::lookup::Shown;
use super::{Board, Card};

/// The ids before a step that mean something else after it. `None` if nobody
/// knows which card it is now.
pub type Moved = BTreeMap<String, Option<String>>;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Numbering {
    /// Grows with a change that gives cards other ids, and only then.
    pub number: u64,
    /// The last step, from the number before to this one.
    pub moved: Moved,
    /// This change has made the step already.
    #[serde(skip)]
    pub is_new: bool,
}

impl Numbering {
    /// However often a change moves ids, it is one step.
    pub(super) fn step(&mut self, mut moved: Moved) {
        if moved.is_empty() {
            return;
        }
        if !self.is_new {
            self.number += 1;
            self.moved = moved;
            self.is_new = true;
            return;
        }
        for now in self.moved.values_mut() {
            if let Some(next) = now.as_ref().and_then(|id| moved.remove(id)) {
                *now = next;
            }
        }
        for (old, new) in moved {
            self.moved.entry(old).or_insert(new);
        }
    }
}

/// A card as somebody names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardRef {
    pub id: String,
    /// The number of the board on which it had this id. `None` if somebody does
    /// not know that there is one.
    pub seen: Option<u64>,
}

impl CardRef {
    pub fn new(id: &str, seen: Option<u64>) -> Self {
        CardRef {
            id: id.to_owned(),
            seen,
        }
    }
}

impl From<&str> for CardRef {
    fn from(id: &str) -> Self {
        CardRef::new(id, None)
    }
}

impl From<&String> for CardRef {
    fn from(id: &String) -> Self {
        CardRef::new(id, None)
    }
}

impl From<&Shown> for CardRef {
    fn from(shown: &Shown) -> Self {
        CardRef::new(&shown.card.id, Some(shown.numbering))
    }
}

impl Board {
    /// The id that a card has now. `None` if nobody can say that for certain.
    pub fn id_now(&self, card: &CardRef) -> Option<String> {
        let Numbering { number, moved, .. } = &self.more.numbering;
        let id = Some(card.id.clone());
        let known = self.card(&card.id);
        let is_last = card.seen.and_then(|seen| seen.checked_add(1)) == Some(*number);
        // Only the ids of lines ever belong to something else. An id of a
        // conversation can do that once: when two that parted get a card each.
        if known.is_some_and(|known| !known.is_line()) {
            let moved = moved.get(&card.id).filter(|_| is_last);
            return moved.cloned().flatten().or(id);
        }
        let words = known.and_then(Card::line_words);
        let is_same = |other: &&Card| other.line_words() == words;
        match card.seen {
            None if words.is_some() && self.cards.iter().filter(is_same).count() > 1 => None,
            Some(_) if is_last => moved.get(&card.id).cloned().unwrap_or(id),
            Some(seen) if seen != *number => None,
            _ => id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::away::Branches;
    use super::super::shelf::candidates;
    use super::super::{Findings, Stage, paper};
    use super::*;

    /// As the service does it: every change reads the files of the board.
    fn scan(board: Board, text: &str) -> Board {
        let (first, rest) = board.split();
        let mut board = first.join(rest);
        let file = candidates(&["TODO.md".to_owned()]).remove(0);
        let findings = paper::read(&file, text, |_| String::new());
        board.recognise(&findings, &Branches::default());
        board.merge(Findings::of(findings, Vec::new()), None, "2026-12-26");
        board
    }

    /// The line of the card that somebody means.
    fn line(board: &Board, id: &str, seen: Option<u64>) -> Option<usize> {
        let id = board.id_now(&CardRef::new(id, seen))?;
        board.card(&id)?.file.as_ref()?.line
    }

    #[test]
    fn an_older_id_leads_to_the_same_line_or_nowhere() {
        let board = scan(Board::default(), "- [ ] Tests\n- [ ] Tests\n- [ ] Sort\n");
        let ids: Vec<String> = board.cards.iter().map(|card| card.id.clone()).collect();
        let lines = |board: &Board, seen: Option<u64>| {
            let lines = ids.iter().map(|id| line(board, id, seen));
            lines.collect::<Vec<_>>()
        };
        let all = [Some(1), Some(2), Some(3)];
        assert_eq!(lines(&board, Some(0)), all);

        let text = "- [ ] [WIP] Tests\n- [ ] Tests\n- [ ] Sort\n";
        let mut board = scan(board, text);
        assert_eq!(board.more.numbering.number, 1);
        assert_eq!(lines(&board, Some(0)), all);
        // It has this id now, for somebody who knows that.
        assert_eq!(line(&board, &ids[0], Some(1)), Some(2));
        // Reading again is no step, whatever else is in the file.
        for more in ["", "- [ ] Print\n", "- [ ] Print\n- [x] Copy\n"] {
            board = scan(board, &format!("{text}{more}"));
            assert_eq!(board.more.numbering.number, 1, "{more}");
        }
        assert_eq!(lines(&board, Some(0)), all);

        // Two steps are too many, and a number from the future is none.
        let board = scan(board, "- [ ] [WIP] Tests\n- [ ] [api] Tests\n- [ ] Sort\n");
        assert_eq!(board.more.numbering.number, 2);
        for seen in [0, 3, u64::MAX] {
            assert_eq!(lines(&board, Some(seen)), [None, None, None]);
        }
    }

    #[test]
    fn nobody_knows_which_line_it_is_if_there_are_more_or_fewer() {
        for text in ["- [ ] Tests\n", "- [ ] Tests\n- [ ] Tests\n- [ ] Tests\n"] {
            let board = scan(Board::default(), "- [ ] Tests\n- [ ] Tests\n- [ ] Sort\n");
            let ids: Vec<String> = board.cards.iter().map(|card| card.id.clone()).collect();
            let mut board = scan(board, &format!("- [ ] Sort\n{text}"));
            let lines = ids.iter().map(|id| line(&board, id, Some(0)));
            assert_eq!(lines.collect::<Vec<_>>(), [None, None, Some(1)]);
            // The cards that are there now are clear again.
            assert_eq!(board.more.numbering.number, 1);
            assert_eq!(line(&board, &ids[0], Some(1)), Some(2));
            board = scan(board, &format!("- [ ] Sort\n{text}"));
            assert_eq!(board.more.numbering.number, 1);
        }
        // With one line of these words, taking it out makes nothing unclear.
        let board = scan(Board::default(), "- [ ] Tests\n- [ ] Sort\n");
        assert_eq!(scan(board, "- [ ] Sort\n").more.numbering.number, 0);
    }

    #[test]
    fn other_cards_keep_their_ids_whatever_somebody_has_seen() {
        let mut board = Board::default();
        let card = Card::manual("own".to_owned(), "Tests", "", Stage::Idea, "");
        board.cards.push(card);
        board.more.numbering.number = 7;
        for seen in [None, Some(1), Some(6), Some(7)] {
            let id = board.id_now(&CardRef::new("own", seen));
            assert_eq!(id.as_deref(), Some("own"));
        }
    }

    #[test]
    fn a_step_that_does_not_fit_to_the_marks_is_refused() {
        let board = scan(Board::default(), "- [ ] [WIP] Tests\n- [ ] Tests\n");
        let ids: Vec<String> = board.cards.iter().map(|card| card.id.clone()).collect();
        let board = scan(board, "- [x] Tests\n- [ ] [WIP] Tests\n");
        assert_eq!(board.more.numbering.number, 1);
        for id in &ids {
            assert_eq!(line(&board, id, Some(0)), None);
            // Whoever does not say what they have seen may mean the other one.
            assert_eq!(line(&board, id, None), None);
        }
        assert_eq!(line(&board, &ids[0], Some(1)), Some(2));
        let board = scan(board, "- [x] Tests\n");
        assert_eq!(line(&board, &ids[1], None), Some(1));
    }
}
