//! Whose work is read: which conversations are in the list, and which are in
//! the trash or in the archive. A conversation is in it or not as a whole, with
//! all of its files.

use std::collections::BTreeSet;

use owo_git_domain::board::Talk;
use owo_git_domain::board::trash::Trashed;
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::whole::Files;

use super::board::{Asked, Sorted};
use super::trees::Look;
use super::{Lately, Workspace};
use crate::error::Result;

/// What the conversations of a while did, and how many others there are.
pub(super) struct AtWork {
    /// Those in the archive are at the end, with their helpers. They are in no
    /// list, but somebody can wait for one of them.
    pub everybody: Vec<Played>,
    /// So many are not in the archive.
    pub shown: usize,
    pub older: usize,
    pub trashed: usize,
    /// Conversations in the archive, whenever they were held.
    pub archived: usize,
}

impl AtWork {
    pub fn shown(&self) -> &[Played] {
        &self.everybody[..self.shown]
    }
}

/// The conversations that came to something, and the others.
pub(super) struct TalksAtWork {
    pub talks: Vec<Talk>,
    pub files: Files,
    pub trash: Vec<Trashed>,
    pub archive: Archive,
}

impl TalksAtWork {
    /// Leaves out the conversations without news since then, unless one is
    /// wanted anyway, and says which ones that were.
    pub fn keep_since(&mut self, since: Option<&str>, wanted: impl Fn(&Talk) -> bool) -> Vec<Talk> {
        let is_recent = |talk: &Talk| since.is_none_or(|since| *talk.updated_at >= *since);
        let kept = self
            .talks
            .iter()
            .filter(|talk| is_recent(talk) || wanted(talk));
        let kept = kept.map(|talk| self.files.talk_of(&talk.id).to_owned());
        let kept: BTreeSet<String> = kept.collect();
        let files = &self.files;
        let older = |talk: &mut Talk| !kept.contains(files.talk_of(&talk.id));
        self.talks.extract_if(.., older).collect()
    }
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

    /// Helpers stay with the conversation that owns them.
    pub fn holds(&self, played: &Played) -> bool {
        let owner = played.helper_root.as_deref().unwrap_or(&played.actor.id);
        self.files.contains(owner) || self.files.contains(&played.actor.id)
    }
}

impl Workspace {
    pub(super) async fn lately_at_work(&self, id: &str, lately: Lately) -> Result<AtWork> {
        let mut found = self.talks_at_work(id, Look::Whole).await?;
        let older = found.keep_since(lately.since().as_deref(), |_| false);
        let records = self.whole_talks(&found).await?;
        let archive = found.archive;
        let older = older
            .iter()
            .filter(|talk| !archive.files.contains(&talk.id));
        let mut everybody = self.play(id, Look::Whole, records).await?;
        // The order stays otherwise.
        everybody.sort_by_cached_key(|one| archive.holds(one));
        Ok(AtWork {
            shown: everybody.partition_point(|one| !archive.holds(one)),
            everybody,
            older: older.count(),
            trashed: found.trash.len(),
            archived: archive.talks,
        })
    }

    /// The desks, the lamps and the list ask for this every few seconds, so
    /// nothing in here is copied or found out twice.
    pub(super) async fn talks_at_work(&self, id: &str, look: Look) -> Result<TalksAtWork> {
        let mut board = self.load_board(id)?;
        let talks = self.talks(id, look, &mut board.above).await?;
        let sorted = self.sort_out(id, talks, &board, Asked::ByTimer).await?;
        let archive = Archive::of(&sorted);
        let mut talks = sorted.talks;
        talks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(TalksAtWork {
            files: Files::of(&talks),
            talks,
            trash: sorted.trash,
            archive,
        })
    }
}
