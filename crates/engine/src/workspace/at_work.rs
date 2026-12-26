//! Whose work is read: which conversations are in the list, and which are in
//! the trash or in the archive.

use std::collections::BTreeSet;

use owo_git_domain::board::Talk;
use owo_git_domain::board::trash::{Cause, Trashed};
use owo_git_domain::work::scene::Played;

use super::board::Sorted;
use super::trees::Look;
use super::{Lately, Workspace};
use crate::error::Result;

/// What the conversations of a while did, and how many others there are.
pub(super) struct AtWork {
    pub played: Vec<Played>,
    /// Those in the archive, with their helpers.
    pub put_away: Vec<Played>,
    pub older: usize,
    pub trashed: usize,
    /// Conversations in the archive, whenever they were held.
    pub archived: usize,
}

/// The files of the conversations that came to something, and the others.
pub(super) struct TalksAtWork {
    pub talks: Vec<Talk>,
    pub trash: Vec<Trashed>,
    pub archive: Archive,
}

/// Which conversations are in the archive.
#[derive(Default)]
pub(super) struct Archive {
    files: BTreeSet<String>,
    pub talks: usize,
}

impl Archive {
    fn of(sorted: &Sorted) -> Self {
        let talks = sorted.talks.iter();
        let talks: Vec<&Talk> = talks.filter(|talk| sorted.archived.holds(talk)).collect();
        Archive {
            files: talks
                .iter()
                .flat_map(|talk| talk.files().cloned())
                .collect(),
            talks: talks.len(),
        }
    }

    /// Helpers are named after their conversation, and stay with it.
    pub fn holds(&self, played: &Played) -> bool {
        let id = &played.actor.id;
        self.files.contains(id.split(':').next().unwrap_or(id))
    }
}

impl Workspace {
    pub(super) async fn lately_at_work(&self, id: &str, lately: Lately) -> Result<AtWork> {
        let since = lately.since();
        let TalksAtWork {
            talks,
            trash,
            archive,
        } = self.talks_at_work(id, Look::Whole).await?;
        let is_recent = |talk: &Talk| since.as_ref().is_none_or(|since| talk.updated_at >= *since);
        let (talks, older): (Vec<Talk>, Vec<Talk>) = talks.into_iter().partition(is_recent);
        let older = older
            .iter()
            .filter(|talk| !archive.files.contains(&talk.id));
        let records = self.whole_talks(&talks, &trash).await?;
        let played = self.play(id, Look::Whole, records).await?;
        let (put_away, played) = played.into_iter().partition(|one| archive.holds(one));
        Ok(AtWork {
            played,
            put_away,
            older: older.count(),
            trashed: trash.len(),
            archived: archive.talks,
        })
    }

    pub(super) async fn talks_at_work(&self, id: &str, look: Look) -> Result<TalksAtWork> {
        let mut board = self.load_board(id)?;
        let mut talks = self.talks(id, look, &mut board.above).await?;
        let sorted = self.sort_out(id, talks.clone(), &board).await?;
        let archive = Archive::of(&sorted);
        let mut trash = sorted.trash;
        // What was sent again in other words was work all the same.
        trash.retain(|item| item.cause != Cause::Resent);
        let gone: BTreeSet<&String> = trash
            .iter()
            .flat_map(|item| item.files.iter().map(|file| &file.talk))
            .collect();
        // A command alone says nothing about the project.
        talks.retain(|talk| !gone.contains(&talk.id) && !talk.requests.is_empty());
        // A conversation that was moved has two files. The newer one counts.
        talks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        let mut known = BTreeSet::new();
        talks.retain(|talk| known.insert(talk.id.clone()));
        Ok(TalksAtWork {
            talks,
            trash,
            archive,
        })
    }
}
