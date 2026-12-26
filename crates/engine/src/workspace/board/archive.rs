//! The archive: conversations that are over, but worth keeping. The Claude
//! desktop app has one, and the user can add to it here or take something out.
//! That is only noted in the data of this program. See ADR-0069.

use owo_git_domain::board::archived::{AppArchive, Archived, ArchivedTalk};
use owo_git_domain::board::trash::Trashed;
use owo_git_domain::board::{Agent, Board, Talk};

use crate::error::{EngineError, Result};
use crate::workspace::Workspace;
use crate::workspace::trees::Look;

impl Workspace {
    pub(super) async fn archived(&self, board: &Board) -> Result<Archived> {
        // It is about conversations of Claude, so the same answer counts.
        let app = match self.allowed_agents().contains(&Agent::Claude) {
            true => self.boards.library.app_archive().await?,
            false => AppArchive::default(),
        };
        Ok(board.archived(app))
    }

    /// Whoever was active last comes first.
    pub async fn archive(&self, id: &str) -> Result<Vec<ArchivedTalk>> {
        let mut board = self.load_board(id)?;
        let sorted = self.sorted_talks(id, Look::Whole, &mut board).await?;
        Ok(sorted.archived.list(&sorted.talks))
    }

    /// Puts conversations into the archive or takes them out. No file changes,
    /// neither of the agents nor of the desktop app.
    pub async fn archive_talks(
        &self,
        id: &str,
        talks: &[String],
        archived: bool,
    ) -> Result<Vec<ArchivedTalk>> {
        let mut board = self.load_board(id)?;
        let sorted = self.sorted_talks(id, Look::Whole, &mut board).await?;
        let wanted = sorted.find(talks)?;
        self.change_board(id, |board| {
            for talk in wanted {
                board.archive(talk, archived, &sorted.archived);
            }
            Ok(())
        })?;
        self.archive(id).await
    }
}

/// Conversations that were read and sorted.
pub(in crate::workspace) struct Sorted {
    pub talks: Vec<Talk>,
    pub trash: Vec<Trashed>,
    pub archived: Archived,
}

impl Sorted {
    /// By the ids of any of their files. All of them, or an error.
    pub(super) fn find(&self, ids: &[String]) -> Result<Vec<&Talk>> {
        let find = |id: &String| {
            let found = self.talks.iter().find(|talk| talk.is(id));
            found.ok_or_else(|| EngineError::new("unknown_talk", id))
        };
        ids.iter().map(find).collect()
    }
}
