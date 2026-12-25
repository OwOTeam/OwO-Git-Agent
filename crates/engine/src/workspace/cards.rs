//! What the user does with single cards of the board, and with their order.

use owo_git_domain::board::order::{Beside, Rule};
use owo_git_domain::board::{Board, Card, Origin, Stage, labels};
use owo_git_domain::diff::fingerprint;

use super::board::{BoardView, now, now_nanos};
use super::{Workspace, lock};
use crate::error::{EngineError, Result};

const MAX_TITLE: usize = 200;
const MAX_NOTE: usize = 4_000;
/// Removed cards that can still be brought back, for each project.
const MOST_REMOVED: usize = 50;

impl Workspace {
    pub fn add_card(&self, id: &str, title: &str, note: &str, stage: Stage) -> Result<BoardView> {
        check_words(title, note)?;
        self.change_board(id, |board| {
            // The time alone is not enough: two cards can come at once.
            let seed = format!("{} {} {title}", now_nanos(), board.cards.len());
            let id = fingerprint(seed.as_bytes());
            board
                .cards
                .push(Card::manual(id, title, note, stage, &now()));
            Ok(())
        })
    }

    pub fn change_card(
        &self,
        id: &str,
        card: &str,
        title: &str,
        note: &str,
        stage: Stage,
        unsorted: bool,
    ) -> Result<BoardView> {
        check_words(title, note)?;
        self.change_board(id, |board| {
            let before = board.places();
            let card = find_card(board, card)?;
            if !card.fits(stage, unsorted) {
                return Err(EngineError::code("bad_request"));
            }
            card.change(title, note, stage, &now());
            if unsorted {
                card.put_back();
            }
            board.forget_moved(&before);
            Ok(())
        })
    }

    /// Only for cards written by hand. The others would come back with the
    /// next scan, so they are moved to "dropped" instead.
    pub fn remove_card(&self, id: &str, card: &str) -> Result<BoardView> {
        let mut removed = None;
        let view = self.change_board(id, |board| {
            if find_card(board, card)?.origin != Origin::Manual {
                return Err(EngineError::code("bad_request"));
            }
            let at = board.cards.iter().position(|other| other.id == card);
            removed = at.map(|at| (at, board.cards.remove(at)));
            Ok(())
        })?;
        if let Some(removed) = removed {
            let mut all = lock(&self.boards.removed);
            let last = all.entry(id.to_owned()).or_default();
            last.push(removed);
            // Nobody can still see the button of an older one.
            let old = last.len().saturating_sub(MOST_REMOVED);
            last.drain(..old);
        }
        Ok(view)
    }

    /// Takes back [`Self::remove_card`], with labels, importance, place and
    /// claims.
    pub fn restore_card(&self, id: &str, card: &str) -> Result<BoardView> {
        let removed = {
            let all = lock(&self.boards.removed);
            let mut last = all.get(id).into_iter().flatten().rev();
            last.find(|(_, removed)| removed.id == card).cloned()
        };
        let (at, removed) = removed.ok_or_else(|| EngineError::new("unknown_card", card))?;
        self.change_board(id, |board| {
            if board.card(card).is_none() {
                board.cards.insert(at.min(board.cards.len()), removed);
            }
            Ok(())
        })
    }

    /// Labels that only this board knows. The next scan keeps them.
    pub fn label_card(&self, id: &str, card: &str, labels: &[String]) -> Result<BoardView> {
        self.change_board(id, |board| {
            find_card(board, card)?.set_labels(labels);
            Ok(())
        })
    }

    /// `None` leaves it to the marks again.
    pub fn weigh_card(&self, id: &str, card: &str, weight: Option<u8>) -> Result<BoardView> {
        if weight.is_some_and(|weight| weight > labels::MOST) {
            return Err(EngineError::code("bad_request"));
        }
        self.change_board(id, |board| {
            find_card(board, card)?.more.weight = weight;
            Ok(())
        })
    }

    /// Moves a card into a column, and there next to another one.
    pub fn place_card(
        &self,
        id: &str,
        card: &str,
        (stage, unsorted): (Stage, bool),
        beside: Option<Beside>,
    ) -> Result<BoardView> {
        self.change_board(id, |board| {
            let before = board.places();
            let moved = find_card(board, card)?;
            if !moved.fits(stage, unsorted) {
                return Err(EngineError::code("bad_request"));
            }
            // Within its column, only the order changes and not the card.
            if (moved.stage, moved.unsorted) != (stage, unsorted) {
                let (title, note) = (moved.title.clone(), moved.note.clone());
                moved.change(&title, &note, stage, &now());
                if unsorted {
                    moved.put_back();
                }
                board.forget_moved(&before);
            }
            match beside {
                // The other card may have gone while this one was dragged.
                Some(beside) if !board.place(card, beside) => {
                    Err(EngineError::new("unknown_card", card))
                }
                _ => Ok(()),
            }
        })
    }

    /// `mine` replaces the order of the user, for example with the one a model
    /// proposed, or with the one before.
    pub fn arrange_board(
        &self,
        id: &str,
        rule: Rule,
        mine: Option<Vec<String>>,
    ) -> Result<BoardView> {
        self.change_board(id, |board| {
            board.arrange(rule, mine);
            Ok(())
        })
    }
}

pub(super) fn find_card<'a>(board: &'a mut Board, id: &str) -> Result<&'a mut Card> {
    let card = board.cards.iter_mut().find(|card| card.id == id);
    card.ok_or_else(|| EngineError::new("unknown_card", id))
}

pub(super) fn check_words(title: &str, note: &str) -> Result<()> {
    let fits = !title.trim().is_empty()
        && title.chars().count() <= MAX_TITLE
        && note.chars().count() <= MAX_NOTE;
    fits.then_some(())
        .ok_or_else(|| EngineError::code("bad_request"))
}
