//! The order in which a model would do the open work. It names cards by a letter
//! and a number, and only what can be found on the board counts.

use serde::Deserialize;

use super::order::{Rule, Suggested, Suggestion};
use super::question::Question;
use super::{Board, shorten};

/// Nobody reads a longer list, and the rest follows by importance.
pub(super) const MOST_ADVICE: usize = 30;
const REASON_CHARS: usize = 160;

/// One entry of the answer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Advice {
    /// `N1` is the first card of the answer, `C1` the first card the model was
    /// shown, and `D1` the first one that belongs to the developer.
    pub card: String,
    #[serde(default)]
    pub reason: String,
}

impl Board {
    /// `written` are the ids of the cards that came from the answer, in its order.
    pub(super) fn suggest(
        &mut self,
        order: Vec<Advice>,
        written: &[Option<String>],
        question: &Question,
        now: &str,
    ) {
        let find = |name: &str| -> Option<String> {
            let name = name.trim();
            let letter = name.chars().next()?;
            let number: usize = name[letter.len_utf8()..].trim().parse().ok()?;
            let index = number.checked_sub(1)?;
            match letter.to_ascii_uppercase() {
                'N' => written.get(index)?.clone(),
                'C' => question.cards.get(index).cloned(),
                'D' => question.kept.get(index).cloned(),
                _ => None,
            }
        };
        let mut cards: Vec<Suggested> = Vec::new();
        for advice in order {
            let card = find(&advice.card).and_then(|id| self.card(&id));
            let fits = |id: &str| cards.iter().all(|other| other.id != id);
            if let Some(card) = card
                && card.stage.is_open()
                && !self.is_covered(card)
                && fits(&card.id)
                && cards.len() < MOST_ADVICE
            {
                cards.push(Suggested {
                    id: card.id.clone(),
                    reason: shorten(&advice.reason, REASON_CHARS),
                });
            }
        }
        self.more.suggested = (!cards.is_empty()).then(|| Suggestion {
            at: now.to_owned(),
            cards,
        });
    }

    /// Without a proposal, there is nothing to sort by.
    pub(super) fn forget_suggestion(&mut self) {
        self.more.suggested = None;
        if self.more.order == Rule::Suggested {
            let by_hand = !self.more.mine.is_empty();
            self.more.order = if by_hand { Rule::Mine } else { Rule::Weight };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Card, Stage};
    use super::*;

    #[test]
    fn only_open_cards_that_exist_are_put_in_order() {
        let card = |id: &str, stage| Card::manual(id.to_owned(), id, "", stage, "2026-12-24");
        let mut board = Board {
            cards: vec![
                card("new", Stage::Planned),
                card("old", Stage::Doing),
                card("covered", Stage::Doing),
                card("mine", Stage::Idea),
                card("over", Stage::Done),
            ],
            ..Board::default()
        };
        board.cards[2].merged_into = Some("new".to_owned());
        let list = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
        let question = Question {
            system: String::new(),
            user: String::new(),
            talks: Vec::new(),
            cards: list(&["old", "covered"]),
            kept: list(&["mine", "over"]),
            left_out: 0,
        };
        let names = [
            "D1", "n2", "C2", "D2", "C1", "D1", "N1", "C9", "X1", "", "é1", "N0",
        ];
        let order = names.map(|name| Advice {
            card: name.to_owned(),
            reason: format!(" because {name} "),
        });
        let written = [None, Some("new".to_owned())];
        board.suggest(order.to_vec(), &written, &question, "2026-12-25");
        let found = board.more.suggested.clone().unwrap().cards;
        let found: Vec<_> = found
            .iter()
            .map(|one| (&one.id[..], &one.reason[..]))
            .collect();
        assert_eq!(
            found,
            [
                ("mine", "because D1"),
                ("new", "because n2"),
                ("old", "because C1")
            ]
        );
        board.more.order = Rule::Suggested;
        board.forget_suggestion();
        assert_eq!(
            (board.more.order, board.more.suggested),
            (Rule::Weight, None)
        );
    }
}
