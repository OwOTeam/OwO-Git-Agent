//! Each conversation once, also if it has several records. The desks, the lamps,
//! the list of conversations and its maps all begin here.

use owo_git_domain::board::trash::Trashed;
use owo_git_domain::work::record::Record;
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::whole::whole;

use super::super::at_work::TalksAtWork;
use super::super::trees::Look;
use super::super::{Lately, Workspace};
use crate::error::Result;

impl Workspace {
    /// Everybody of a week.
    pub(in crate::workspace) async fn at_desks(&self, id: &str, look: Look) -> Result<Vec<Played>> {
        let mut found = self.talks_at_work(id, look).await?;
        found.keep_since(Lately::Week.since().as_deref(), |_| false);
        let records = self.whole_talks(&found).await?;
        self.play(id, look, records).await
    }

    pub(in crate::workspace) async fn whole_talks(
        &self,
        found: &TalksAtWork,
    ) -> Result<Vec<Record>> {
        let records = self.records(&found.talks).await?;
        let mut records = whole(records, &found.files);
        remember(&mut records, &found.trash);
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
            let files = old.files.iter().map(|file| file.talk.clone());
            record.before.splice(0..0, files);
        }
    }
}
