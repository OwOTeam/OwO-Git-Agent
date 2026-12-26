//! Each conversation once, also if it has several records. The desks, the lamps,
//! the list of conversations and its maps all begin here.

use owo_git_domain::board::Talk;
use owo_git_domain::board::trash::Trashed;
use owo_git_domain::work::record::Record;
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::whole::whole;

use super::super::trees::Look;
use super::super::{Lately, Workspace};
use crate::error::Result;

impl Workspace {
    /// Everybody of a week.
    pub(in crate::workspace) async fn at_desks(&self, id: &str, look: Look) -> Result<Vec<Played>> {
        let since = Lately::Week.since().unwrap_or_default();
        let found = self.talks_at_work(id, look).await?;
        let (mut talks, trash) = (found.talks, found.trash);
        talks.retain(|talk| talk.updated_at >= since);
        let records = self.whole_talks(&talks, &trash).await?;
        self.play(id, look, records).await
    }

    pub(in crate::workspace) async fn whole_talks(
        &self,
        talks: &[Talk],
        trash: &[Trashed],
    ) -> Result<Vec<Record>> {
        let mut records = whole(self.records(talks).await?);
        remember(&mut records, trash);
        Ok(records)
    }
}

/// A short conversation is copied from its beginning. Then the old record has
/// nothing of its own and is in the trash, but something can still know its id.
fn remember(records: &mut [Record], trash: &[Trashed]) {
    // The newest comes first, and a copy can have been copied itself.
    for old in trash {
        let Some(newer) = &old.newer else { continue };
        let is_it = |one: &&mut Record| one.agent == old.agent && one.is(newer);
        if let Some(record) = records.iter_mut().find(is_it) {
            record.before.insert(0, old.talk.clone());
        }
    }
}
