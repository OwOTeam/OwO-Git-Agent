//! The order of the cards. The user picks a rule, or puts them in order by hand.
//! One list holds the whole board, and a column shows its part of it.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Board, Card, Origin, Stage};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// The most important first, then the latest. Without any marks, this is the
    /// order of version 0.1.0.
    #[default]
    Weight,
    /// By hand.
    Mine,
    /// As a model proposed it.
    Suggested,
    Recent,
    /// Who came first onto the board.
    First,
}

/// The order a model proposes. It changes nothing until the user takes it over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggestion {
    pub at: String,
    /// The most urgent first.
    pub cards: Vec<Suggested>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggested {
    pub id: String,
    pub reason: String,
}

/// The column of every card, and whether it waits above them.
pub type Places = BTreeMap<String, (Stage, bool)>;

/// Next to which card the user let go of another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beside<'a> {
    Before(&'a str),
    After(&'a str),
}

impl Card {
    /// Whether the user can move the card there. Old ticks are over, so there
    /// is no place for them among what is still to do.
    pub fn fits(&self, stage: Stage, unsorted: bool) -> bool {
        if !self.more.finished.is_empty() {
            return !unsorted && matches!(stage, Stage::Done | Stage::Archived);
        }
        // Only plans in files wait for the user to sort them.
        !unsorted || self.origin == Origin::File
    }
}

impl Board {
    /// All cards that are shown, in the order the user chose.
    pub fn in_order(&self) -> Vec<&Card> {
        let shown = self.cards.iter().filter(|card| !self.is_covered(card));
        let mut cards: Vec<&Card> = shown.collect();
        // The order of the file is the order in which they came.
        if self.more.order == Rule::First {
            return cards;
        }
        cards.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        if self.more.order == Rule::Recent {
            return cards;
        }
        // How important something was does not matter once it is over.
        cards.sort_by_key(|card| {
            Reverse(if card.stage.is_open() {
                card.weight()
            } else {
                0
            })
        });
        match self.more.order {
            Rule::Mine => self.by_hand(cards),
            Rule::Suggested => {
                let list = self.more.suggested.iter().flat_map(|list| &list.cards);
                let list: Vec<&str> = list.map(|one| one.id.as_str()).collect();
                let place = |card: &&Card| list.iter().position(|id| *id == card.id);
                cards.sort_by_key(|card| place(card).unwrap_or(list.len()));
                cards
            }
            _ => cards,
        }
    }

    /// Cards that the user has not placed yet stand behind those of the same
    /// importance, or above what was finished before. The others stay.
    fn by_hand<'a>(&'a self, cards: Vec<&'a Card>) -> Vec<&'a Card> {
        let (placed, new): (Vec<&Card>, Vec<&Card>) = cards
            .into_iter()
            .partition(|card| self.more.mine.contains(&card.id));
        let mut order = placed;
        order.sort_by_key(|card| self.more.mine.iter().position(|id| *id == card.id));
        for card in new {
            let is_later = |other: &&Card| {
                // What is over has no urgency, so the latest stands above.
                let is_less = match card.stage.is_open() {
                    true => other.weight() < card.weight(),
                    false => other.updated_at <= card.updated_at,
                };
                is_less && other.stage == card.stage && other.unsorted == card.unsorted
            };
            let at = order.iter().position(is_later).unwrap_or(order.len());
            order.insert(at, card);
        }
        order
    }

    /// Puts a card next to another one. From then on, the order is by hand and
    /// begins with what the user has just seen. `false` if one is missing.
    pub fn place(&mut self, card: &str, beside: Beside) -> bool {
        let (Beside::Before(other) | Beside::After(other)) = beside;
        let mut order: Vec<String> = self.in_order().iter().map(|card| card.id.clone()).collect();
        if card == other || !order.iter().any(|id| id == card) {
            return false;
        }
        order.retain(|id| id != card);
        let Some(at) = order.iter().position(|id| id == other) else {
            return false;
        };
        let at = at + usize::from(matches!(beside, Beside::After(_)));
        order.insert(at, card.to_owned());
        self.more.mine = self.with_binned(order);
        self.more.order = Rule::Mine;
        true
    }

    pub fn places(&self) -> Places {
        let cards = self.cards.iter();
        cards
            .map(|card| (card.id.clone(), (card.stage, card.unsorted)))
            .collect()
    }

    /// In another column, the place that the user gave a card says nothing.
    pub fn forget_moved(&mut self, before: &Places) {
        let now = self.places();
        let stayed = |id: &String| now.contains_key(id) && now.get(id) == before.get(id);
        self.more.mine.retain(stayed);
    }

    /// Takes over a whole order, such as the one of a model or the one before.
    pub fn arrange(&mut self, rule: Rule, mine: Option<Vec<String>>) {
        self.more.order = rule;
        if let Some(mine) = mine {
            let mut known: Vec<String> = Vec::new();
            for id in mine {
                if self.card(&id).is_some() && !known.contains(&id) {
                    known.push(id);
                }
            }
            self.more.mine = self.with_binned(known);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cards called by their place, the latest last.
    fn board(cards: &[(u8, Stage)]) -> Board {
        let cards = cards.iter().enumerate().map(|(index, (weight, stage))| {
            let at = format!("2026-12-{:02}", index + 1);
            let mut card = Card::manual(index.to_string(), "Card", "", *stage, &at);
            card.more.marked = *weight;
            card
        });
        Board {
            cards: cards.collect(),
            ..Board::default()
        }
    }

    fn order(board: &Board) -> String {
        board.in_order().iter().map(|card| &card.id[..]).collect()
    }

    const PLANNED: Stage = Stage::Planned;

    #[test]
    fn each_rule_has_its_own_order() {
        let mut board = board(&[(0, PLANNED), (2, PLANNED), (0, PLANNED), (3, Stage::Done)]);
        let suggested = |id: &str| Suggested {
            id: id.to_owned(),
            reason: String::new(),
        };
        board.more.suggested = Some(Suggestion {
            at: String::new(),
            cards: vec![suggested("2"), suggested("gone"), suggested("0")],
        });
        for (rule, expected) in [
            (Rule::Weight, "1320"),
            (Rule::Recent, "3210"),
            (Rule::First, "0123"),
            (Rule::Suggested, "2013"),
        ] {
            board.arrange(rule, None);
            assert_eq!(order(&board), expected, "{rule:?}");
        }
    }

    #[test]
    fn dragging_begins_with_what_was_there() {
        let mut board = board(&[(0, PLANNED), (2, PLANNED), (0, PLANNED)]);
        assert_eq!(order(&board), "120");
        assert!(board.place("0", Beside::Before("1")));
        assert_eq!(
            (order(&board), board.more.order),
            ("012".to_owned(), Rule::Mine)
        );
        assert!(board.place("0", Beside::After("2")));
        assert_eq!(order(&board), "120");
        assert!(!board.place("0", Beside::Before("7")));
        assert!(!board.place("7", Beside::Before("0")));
        assert_eq!(order(&board), "120");
    }

    #[test]
    fn a_new_card_moves_none_that_was_placed() {
        let mut board = board(&[(0, PLANNED), (2, PLANNED), (1, PLANNED), (0, Stage::Idea)]);
        let mine = ["0", "3", "1"].map(str::to_owned).to_vec();
        board.arrange(Rule::Mine, Some(mine));
        // Before the first that is less important, in its own column only.
        assert_eq!(order(&board), "2031");
        board.cards[2].more.weight = Some(0);
        assert_eq!(order(&board), "0312");
        // Moved to another column and back, it is new again.
        let before = board.places();
        board.cards[0].stage = Stage::Doing;
        board.forget_moved(&before);
        board.cards[0].stage = PLANNED;
        assert_eq!(order(&board), "3120");
    }

    #[test]
    fn what_was_finished_last_stands_above_the_others() {
        let mut board = board(&[(0, Stage::Done), (3, Stage::Done), (0, Stage::Done)]);
        board.arrange(Rule::Mine, Some(vec!["1".to_owned(), "0".to_owned()]));
        assert_eq!(order(&board), "210");
    }
}
