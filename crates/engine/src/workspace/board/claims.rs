//! Who works on a card: conversations the user picks, and tasks that begin from it.

use owo_git_domain::board::claim::{Claim, Known};
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::board::{Agent, Board};
use serde::Deserialize;

use super::super::cards::find_card;
use super::super::tasks::Task;
use super::{BoardView, Workspace, now};
use crate::error::{EngineError, Result};

/// Gives a card to a conversation or a task, or takes it back.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimWish {
    pub agent: Agent,
    #[serde(default)]
    pub talk: Option<String>,
    /// Counts more than `talk`, because it knows its conversation.
    #[serde(default)]
    pub task: Option<String>,
    pub claimed: bool,
}

impl Workspace {
    /// The conversations of the last scan, the latest first.
    pub fn known_talks(&self, id: &str) -> Result<Vec<Known>> {
        Ok(self.load_board(id)?.more.talks)
    }

    pub fn claim_card(
        &self,
        id: &str,
        card: impl Into<CardRef>,
        wish: &ClaimWish,
    ) -> Result<BoardView> {
        let (talk, task) = (wish.talk.as_deref(), wish.task.as_deref());
        // Before the board is locked, because it reads the file of the task.
        let begun = match task.filter(|_| wish.claimed) {
            Some(task) => Some(claim_of(&self.task(id, task)?)),
            None => None,
        };
        self.change_board(id, |board| {
            if !wish.claimed {
                find_card(board, card.into())?.unclaim(talk, task);
                return Ok(());
            }
            let claim = match (begun, talk) {
                (Some(claim), _) => claim,
                (None, Some(talk)) => {
                    let known = board.known_talk(wish.agent, talk);
                    let known = known.ok_or_else(|| EngineError::new("unknown_talk", talk))?;
                    known.claim(&now())
                }
                (None, None) => return Err(EngineError::code("bad_request")),
            };
            let card = find_card(board, card.into())?;
            if !card.can_be_claimed() {
                return Err(EngineError::code("bad_request"));
            }
            card.claim(claim);
            Ok(())
        })
    }

    /// The task has begun already, so a card that is gone must not stop it.
    pub(in super::super) fn claim_for_task(&self, id: &str, card: CardRef, task: &Task) {
        let wish = ClaimWish {
            agent: task.agent,
            talk: None,
            task: Some(task.id.clone()),
            claimed: true,
        };
        if let Err(error) = self.claim_card(id, card, &wish) {
            tracing::warn!(%error, "the card does not know its task");
        }
    }

    /// Saves which conversations the tasks have, before one of them is removed.
    pub(in super::super) fn keep_claims(&self, id: &str) {
        if let Err(error) = self.change_board(id, |_| Ok(())) {
            tracing::warn!(%error, "the cards do not know the conversation of a task");
        }
    }

    /// Agents name their conversation a moment after a task has begun. A task
    /// that was removed is only its conversation from then on.
    pub(super) fn follow_tasks(&self, id: &str, board: &mut Board) {
        for card in &mut board.cards {
            for claim in &mut card.more.claims {
                let Some(task) = &claim.task else { continue };
                match self.task(id, task) {
                    Ok(task) => claim.talk = task.conversation.or(claim.talk.take()),
                    Err(error) if error.code == "unknown_task" => claim.task = None,
                    Err(error) => tracing::warn!(%error, "a card has a task that cannot be read"),
                }
            }
            // It was removed before it had begun: nobody works on this card.
            let claims = &mut card.more.claims;
            claims.retain(|claim| claim.talk.is_some() || claim.task.is_some());
        }
        // A task only knows the conversation that it has begun.
        board.name_newest();
    }
}

fn claim_of(task: &Task) -> Claim {
    Claim {
        agent: task.agent,
        talk: task.conversation.clone(),
        task: Some(task.id.clone()),
        title: task.title.clone(),
        model: task.model.clone().unwrap_or_default(),
        at: task.created_at.clone(),
    }
}
