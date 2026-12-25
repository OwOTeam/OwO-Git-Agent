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
        let is_box = finding
            .file
            .as_ref()
            .is_some_and(|file| file.line.is_some());
        let known = self.card(&finding.id);
        is_box
            && finding.reason == Some(Reason::Ticked)
            && known.is_none_or(|card| {
                !card.is_kept() && !card.more.watched && card.reason == Some(Reason::Ticked)
            })
    }
}

fn together(path: String, ticks: Vec<Finding>) -> Finding {
    let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
    let newest = ticks.iter().map(|tick| &tick.at).max();
    Finding {
        id: fingerprint(format!("finished {path}").as_bytes()),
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
