//! Splits a board into two files. The first one looks as version 0.1.0 wrote
//! it, because that version refuses a file with anything it does not know, and
//! somebody can go back to it. The second one has the rest that version 1.0.0
//! knows, see ADR-0033, and [`super::beyond`] what is newer.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::more::is_default;
use super::{Board, BoardMore, Card, CardMore, Stage};

/// The second file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rest {
    pub board: BoardMore,
    /// By the id of the card.
    pub cards: BTreeMap<String, RestOfCard>,
    /// Stands for the first file that this one belongs to.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub first: String,
    /// What this file said before the last change. It is written before the
    /// first one, and the program can be stopped in between.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Box<Rest>>,
}

impl Rest {
    /// What belongs to the first file that is there. If another program has
    /// written that one, this is the best there is.
    pub fn of(self, first: &str) -> Rest {
        match self.before {
            Some(before) if self.first != first && before.first == first => *before,
            _ => self,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RestOfCard {
    /// The column, if the first file only has the nearest one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found_stage: Option<Stage>,
    #[serde(skip_serializing_if = "is_default")]
    pub more: CardMore,
}

/// The column of version 0.1.0 that comes closest.
pub(super) fn nearest(stage: Stage) -> Stage {
    match stage {
        Stage::Review => Stage::Doing,
        Stage::Archived => Stage::Done,
        other => other,
    }
}

impl Board {
    /// What goes into the first file, and what goes into the second.
    pub fn split(&self) -> (Board, Rest) {
        let mut first = self.clone();
        let mut rest = Rest {
            board: std::mem::take(&mut first.more),
            ..Rest::default()
        };
        for item in &mut rest.board.trash {
            item.cause = item.cause.known();
        }
        for card in &mut first.cards {
            let real = |stage: Stage| (nearest(stage) != stage).then_some(stage);
            let own = RestOfCard {
                stage: real(card.stage),
                found_stage: card.found_stage.and_then(real),
                more: std::mem::take(&mut card.more),
            };
            card.stage = nearest(card.stage);
            card.found_stage = card.found_stage.map(nearest);
            if !is_default(&own) {
                rest.cards.insert(card.id.clone(), own);
            }
        }
        (first, rest)
    }

    /// Puts the two files together. What the first one says is newer if they do
    /// not fit: version 0.1.0 may have moved a card meanwhile.
    pub fn join(mut self, mut rest: Rest) -> Board {
        self.more = rest.board;
        self.more.numbering.is_new = false;
        for card in &mut self.cards {
            if let Some(own) = rest.cards.remove(&card.id) {
                card.take_back(own);
            }
        }
        self
    }
}

impl Card {
    fn take_back(&mut self, own: RestOfCard) {
        let fits = |real: &Stage, saved: Stage| nearest(*real) == saved;
        self.more = own.more;
        if let Some(stage) = own.stage.filter(|stage| fits(stage, self.stage)) {
            self.stage = stage;
        }
        if self.stage != Stage::Archived {
            self.more.archived_at = None;
            self.more.news = false;
        }
        self.found_stage = self.found_stage.map(|saved| {
            own.found_stage
                .filter(|real| fits(real, saved))
                .unwrap_or(saved)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(stages: &[Stage]) -> Board {
        let cards = stages.iter().enumerate().map(|(index, stage)| {
            let mut card = Card::manual(index.to_string(), "Card", "", *stage, "2026-12-24");
            card.found_stage = Some(*stage);
            card
        });
        Board {
            cards: cards.collect(),
            ..Board::default()
        }
    }

    const ALL: [Stage; 7] = [
        Stage::Idea,
        Stage::Planned,
        Stage::Doing,
        Stage::Review,
        Stage::Done,
        Stage::Archived,
        Stage::Dropped,
    ];

    #[test]
    fn both_files_together_are_the_same_board() {
        let mut board = board(&ALL);
        board.more.rules = 1;
        board.cards[5].more.news = true;
        let (first, rest) = board.split();
        let known = |card: &Card| !matches!(card.stage, Stage::Review | Stage::Archived);
        assert!(first.cards.iter().all(known));
        assert_eq!(first.cards[3].found_stage, Some(Stage::Doing));
        // Only cards with something to add are in there.
        assert_eq!(rest.cards.keys().collect::<Vec<_>>(), ["3", "5"]);
        assert_eq!(first.join(rest), board);
    }

    #[test]
    fn what_the_old_version_did_meanwhile_counts() {
        let (mut first, rest) = board(&[Stage::Review, Stage::Archived, Stage::Review]).split();
        first.cards[0].stage = Stage::Planned;
        first.cards[1].stage = Stage::Doing;
        first.cards.remove(2);
        let both = first.join(rest);
        let stages: Vec<_> = both.cards.iter().map(|card| card.stage).collect();
        assert_eq!(stages, [Stage::Planned, Stage::Doing]);
        assert_eq!(both.cards[1].more, CardMore::default());
    }

    #[test]
    fn a_change_that_was_cut_off_never_happened() {
        let both = |first: &str, now: &str| {
            let rest = |first: &str, rules: u32| Rest {
                board: BoardMore {
                    rules,
                    ..BoardMore::default()
                },
                first: first.to_owned(),
                ..Rest::default()
            };
            let before = Some(Box::new(rest("old", 1)));
            let saved = Rest {
                before,
                ..rest(first, 2)
            };
            saved.of(now).board.rules
        };
        assert_eq!(both("new", "new"), 2);
        assert_eq!(both("new", "old"), 1);
        // Another program has written the first file.
        assert_eq!(both("new", "other"), 2);
        // Only the second file was different.
        assert_eq!(both("old", "old"), 2);
    }
}
