//! The trash of the board: conversations that came to nothing. The rules are
//! in `domain/board/trash.rs`, and ADR-0034 says when a file may be deleted.

use std::ops::Deref;

use owo_git_domain::board::trash::{Piece, Spared, Trashed, sort_out};
use owo_git_domain::board::{Board, Talk};
use owo_git_domain::time::rfc3339;
use serde::{Deserialize, Serialize};

use super::{BoardView, now_seconds};
use crate::error::Result;
use crate::talks::{Refusal, Removal, STILL_GOING};
use crate::workspace::Workspace;
use crate::workspace::trees::Look;

/// A conversation the user wants to delete, with the size they were shown.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeenTalk {
    pub talk: String,
    pub bytes: u64,
}

/// A conversation in the trash, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrashedView {
    #[serde(flatten)]
    pub item: Trashed,
    /// Its files, the oldest first.
    pub files: Vec<Piece>,
}

impl From<&Trashed> for TrashedView {
    fn from(item: &Trashed) -> Self {
        TrashedView {
            item: item.clone(),
            files: item.files.clone(),
        }
    }
}

impl Deref for TrashedView {
    type Target = Trashed;

    fn deref(&self) -> &Trashed {
        &self.item
    }
}

/// For one line above the board. Empty once the user has answered it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TrashNews {
    pub talks: Vec<String>,
    /// Of all their files.
    pub bytes: u64,
}

impl TrashNews {
    pub(super) fn of(board: &Board) -> Self {
        TrashNews {
            talks: board.new_in_trash().map(|item| item.talk.clone()).collect(),
            bytes: board.new_in_trash().map(|item| item.bytes).sum(),
        }
    }
}

/// What became of the conversations the user wanted to delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemovedTalks {
    pub board: BoardView,
    pub talks: Vec<Removal>,
}

impl Workspace {
    /// The conversations about a project, each once with all its files, and
    /// those that came to nothing.
    pub(in crate::workspace) async fn sorted_talks(
        &self,
        id: &str,
        look: Look,
        board: &mut Board,
    ) -> Result<(Vec<Talk>, Vec<Trashed>)> {
        let talks = self.talks(id, look, &mut board.above).await?;
        self.sort_out(id, talks, board)
    }

    pub(in crate::workspace) fn sort_out(
        &self,
        id: &str,
        talks: Vec<Talk>,
        board: &Board,
    ) -> Result<(Vec<Talk>, Vec<Trashed>)> {
        let spared = Spared {
            talks: self.task_conversations(id)?.into_iter().collect(),
            put_back: board.more.put_back.clone(),
            unanswered: board.talks_of_kept_cards(),
            changed: board.talks_of_changed_cards(),
            active_since: rfc3339(now_seconds() - STILL_GOING as i64),
        };
        let (kept, mut trash) = sort_out(talks, &spared);
        for item in &mut trash {
            for file in &mut item.files {
                file.bytes = self.boards.library.bytes(item.agent, &file.talk);
            }
            item.bytes = item.files.iter().map(|file| file.bytes).sum();
        }
        Ok((kept, trash))
    }

    /// The user has heard that these are in the trash now.
    pub fn tell_trash(&self, id: &str, talks: &[String]) -> Result<BoardView> {
        self.change_board(id, |board| {
            board.tell(talks);
            Ok(())
        })
    }

    /// Takes conversations out of the trash, for good. Without `back`, the
    /// rules decide about them again.
    pub async fn put_talks_back(
        &self,
        id: &str,
        talks: &[String],
        back: bool,
    ) -> Result<BoardView> {
        self.change_board(id, |board| {
            board.put_talks_back(talks, back);
            Ok(())
        })?;
        self.scan_board(id, None, None).await
    }

    /// What deleting these conversations would do.
    pub async fn plan_removal(&self, id: &str, talks: &[String]) -> Result<Vec<Removal>> {
        // The trash as it is now, not as it was shown.
        let mut board = self.load_board(id)?;
        let trash = self.sorted_talks(id, Look::Whole, &mut board).await?.1;
        let trash = trash.into_iter().filter(|item| talks.contains(&item.talk));
        let files = |item: Trashed| item.files.into_iter().map(|file| file.talk).collect();
        let known = trash.map(|item| (item.agent, files(item))).collect();
        let (places, others) = self.all_places_of(id, &board.above).await?;
        let library = &self.boards.library;
        let mut plan = library.plan_removal(known, &places, &others).await?;
        for talk in talks {
            if !plan.iter().any(|removal| removal.talk == *talk) {
                plan.push(Removal::refused(talk, Refusal::Wanted));
            }
        }
        Ok(plan)
    }

    /// Deletes conversations that are in the trash and look as they did when
    /// the user agreed.
    pub async fn remove_talks(&self, id: &str, seen: &[SeenTalk]) -> Result<RemovedTalks> {
        let names: Vec<String> = seen.iter().map(|item| item.talk.clone()).collect();
        let mut talks = self.plan_removal(id, &names).await?;
        for removal in &mut talks {
            if removal.refused.is_some() {
                continue;
            }
            let is_same =
                |item: &SeenTalk| item.talk == removal.talk && item.bytes == removal.bytes;
            if seen.iter().any(is_same) {
                self.boards.library.remove(removal).await?;
            } else {
                removal.refused = Some(Refusal::Changed);
            }
        }
        let board = self.scan_board(id, None, None).await?;
        Ok(RemovedTalks { board, talks })
    }
}
