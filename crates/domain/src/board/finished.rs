//! Puts old ticks together. A list keeps everything that was ever done, and one
//! card for each would bury what was finished lately.

use std::collections::BTreeMap;

use super::{Board, Entry, Finding, Origin, Paper, Reason, Stage};
use crate::diff::fingerprint;

/// A single one says more under its own name.
const FROM: usize = 2;

impl Board {
    /// Boxes that were ticked before the board knew them become one card for
    /// each file. What the board saw being finished keeps its own card, and so
    /// does what the user changed.
    pub(super) fn gather(&self, open: Vec<Finding>) -> Vec<Finding> {
        let (old, mut open): (Vec<_>, Vec<_>) = open
            .into_iter()
            .partition(|finding| self.is_old_tick(finding));
        let mut files: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
        for finding in old {
            let path = finding.file.as_ref().map(|file| file.path.clone());
            files
                .entry(path.unwrap_or_default())
                .or_default()
                .push(finding);
        }
        for (path, ticks) in files {
            if ticks.len() < FROM {
                open.extend(ticks);
            } else {
                open.push(together(path, ticks));
            }
        }
        open
    }

    fn is_old_tick(&self, finding: &Finding) -> bool {
        let known = self.card(&finding.id);
        // It comes back with what the user did to it.
        let mut away = self.more.away.iter();
        let is_back = away.any(|task| task.is_back && task.id == finding.id);
        finding.is_done_box()
            && !is_back
            && known.is_none_or(|card| {
                !card.is_kept() && !card.more.watched && card.reason == Some(Reason::Ticked)
            })
    }
}

impl Finding {
    /// A ticked box. Not one that a mark puts away or gives up as well, because
    /// that says more than the tick.
    pub(super) fn is_done_box(&self) -> bool {
        let is_box = self.file.as_ref().is_some_and(|file| file.line.is_some());
        is_box && self.reason == Some(Reason::Ticked) && self.stage == Stage::Done
    }
}

/// Of the card for the old ticks of a file.
pub(super) fn id_of_ticks(path: &str) -> String {
    fingerprint(format!("finished {path}").as_bytes())
}

fn together(path: String, ticks: Vec<Finding>) -> Finding {
    let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
    let newest = ticks.iter().map(|tick| &tick.at).max();
    Finding {
        id: id_of_ticks(&path),
        // The interface says how many there are, in the language of the user.
        title: name,
        note: String::new(),
        stage: Stage::Done,
        origin: Origin::File,
        reason: Some(Reason::Ticked),
        labels: Vec::new(),
        weight: 0,
        open_steps: Vec::new(),
        sources: Vec::new(),
        seen: None,
        unsorted: false,
        at: newest.cloned().unwrap_or_default(),
        file: Some(Paper {
            path,
            line: None,
            done: ticks.len(),
            all: ticks.len(),
        }),
        finished: ticks
            .into_iter()
            .map(|tick| Entry {
                title: tick.title,
                note: tick.note,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Findings, paper, shelf};
    use super::*;

    fn scan(board: &mut Board, text: &str) {
        let file = shelf::candidates(&["docs/TODO.md".to_owned()]).remove(0);
        let open = paper::read(&file, text, |line| format!("2026-12-{:02}", line.unwrap()));
        let settled = Vec::new();
        board.merge(Findings::of(open, settled), None, "2026-12-24");
    }

    /// The titles of all cards, and how many old ticks they stand for.
    fn cards(board: &Board) -> Vec<(&str, usize)> {
        let cards = board.cards.iter();
        let mut cards: Vec<_> = cards
            .map(|card| (&card.title[..], card.more.finished.len()))
            .collect();
        cards.sort_unstable();
        cards
    }

    #[test]
    fn old_ticks_share_a_card_and_new_ones_do_not() {
        let mut board = Board::default();
        scan(&mut board, "- [x] a\n- [ ] b\n- [x] **c**: why\n");
        assert_eq!(cards(&board), [("TODO.md", 2), ("b", 0)]);
        let old = board.cards.iter().find(|card| card.title == "TODO.md");
        let old = old.unwrap();
        assert_eq!(
            (old.stage, &old.updated_at[..]),
            (Stage::Done, "2026-12-03")
        );
        assert_eq!(old.more.finished[1].note, "why");

        // Finished under the eyes of the user, also after another scan.
        for _ in 0..2 {
            scan(&mut board, "- [x] a\n- [x] b\n- [x] **c**: why\n");
            assert_eq!(cards(&board), [("TODO.md", 2), ("b", 0)]);
        }
        // Somebody clears a box: it is a card again. Alone, the other has a name.
        scan(&mut board, "- [ ] a\n- [x] b\n- [x] **c**: why\n");
        assert_eq!(cards(&board), [("a", 0), ("b", 0), ("c", 0)]);
    }

    #[test]
    fn a_ticked_line_can_be_put_away_or_given_up() {
        let mut board = Board::default();
        let text = "- [x] [archived] a\n- [x] [deprecated-api] b\n- [x] [WIP] c\n- [x] [done] d\n";
        scan(&mut board, text);
        let stages = |board: &Board| {
            let cards = board.cards.iter();
            let mut cards: Vec<_> = cards
                .map(|card| (card.title.clone(), card.stage, card.reason))
                .collect();
            cards.sort_by(|a, b| a.0.cmp(&b.0));
            cards
        };
        let ticked = |title: &str, stage| (title.to_owned(), stage, Some(Reason::Ticked));
        // A tick ends work in progress, so the last two are old ones.
        let expected = [
            ticked("TODO.md", Stage::Done),
            ticked("a", Stage::Archived),
            ticked("b", Stage::Dropped),
        ];
        assert_eq!(stages(&board), expected);
        scan(&mut board, text);
        assert_eq!(stages(&board), expected);
    }

    #[test]
    fn a_ticked_line_that_was_put_away_leaves_what_the_user_moved() {
        // Before, both of them were just done.
        let text = "- [x] [archived] a\n- [x] [deprecated] b\n- [x] [archived] c\n";
        let mut board = Board::default();
        let file = shelf::candidates(&["docs/TODO.md".to_owned()]).remove(0);
        for mut finding in paper::read(&file, text, |_| "2026-12-01".to_owned()) {
            finding.stage = Stage::Done;
            board.cards.push(super::super::Card::found(finding));
        }
        board.more.rules = 1;
        for card in &mut board.cards[..2] {
            card.change("Mine", "", Stage::Planned, "2026-12-02");
        }
        for _ in 0..2 {
            scan(&mut board, text);
            let stages: Vec<Stage> = board.cards.iter().map(|card| card.stage).collect();
            assert_eq!(stages, [Stage::Planned, Stage::Planned, Stage::Archived]);
        }
    }

    #[test]
    fn cards_from_before_are_put_together_unless_the_user_changed_them() {
        let text = "- [x] a\n- [x] b\n- [x] c\n- [x] d\n";
        let file = shelf::candidates(&["TODO.md".to_owned()]).remove(0);
        let mut board = Board::default();
        for finding in paper::read(&file, text, |_| "2026-12-01".to_owned()) {
            board.cards.push(super::super::Card::found(finding));
        }
        board.cards[1].change("b", "mine", Stage::Planned, "2026-12-02");
        let open = paper::read(&file, text, |_| "2026-12-01".to_owned());
        let settled = Vec::new();
        board.merge(Findings::of(open, settled), None, "2026-12-24");
        assert_eq!(cards(&board), [("TODO.md", 3), ("b", 0)]);
    }
}
