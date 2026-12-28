//! How many commits a project has, and who made them. Counting a long history
//! takes seconds, so the answers are kept until a branch moves.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use owo_git_domain::contributors::Contributors;
use owo_git_domain::zone::Zone;
use serde::Serialize;

use super::locks::Named;
use super::{Workspace, lock};
use crate::error::Result;
use crate::git::Git;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CommitCount {
    pub commits: u32,
    /// Older commits were never downloaded, so there are at least this many.
    pub shallow: bool,
}

/// Points in time in seconds, shared with whoever asked before.
type Times = Arc<Vec<i64>>;

/// The people who were counted, for this state of the history and these days.
type Counted = (String, Zone, Contributors);

/// What was counted last, each with the state of the history it belongs to.
#[derive(Default)]
pub(super) struct Counts {
    /// By project, and whether all branches were counted.
    commits: Mutex<HashMap<(String, bool), (String, CommitCount)>>,
    /// Keep the default count and the last local calendar separately. Opening
    /// the chart should not displace the count used above the history.
    people: Mutex<HashMap<(String, bool), Counted>>,
    /// Whoever asks for the same people meanwhile waits for the first answer
    /// instead of counting them again.
    people_locks: Named,
    /// When the user committed something, by project.
    own: Mutex<HashMap<String, (String, Times)>>,
}

/// Something that changes when a branch moves, or when the older commits of a
/// shallow clone arrive. And whether it is such a clone.
async fn state(git: &Git, all: bool) -> Result<(String, bool)> {
    let cut = git.cut_at().await?;
    let state = format!("{} {cut}", git.tips(all).await?);
    Ok((state, !cut.is_empty()))
}

impl Workspace {
    /// How many commits the list of the history can show.
    pub async fn commit_count(&self, id: &str, all: bool) -> Result<CommitCount> {
        let git = self.git(id)?;
        let (state, shallow) = state(&git, all).await?;
        let place = (id.to_owned(), all);
        if let Some((counted, count)) = lock(&self.counts.commits).get(&place)
            && *counted == state
        {
            return Ok(*count);
        }
        let commits = git.count_history(all).await?;
        let count = CommitCount { commits, shallow };
        lock(&self.counts.commits).insert(place, (state, count));
        Ok(count)
    }

    pub async fn contributors(&self, id: &str) -> Result<Contributors> {
        self.contributors_in(id, Zone::default()).await
    }

    pub async fn contributors_in(&self, id: &str, zone: Zone) -> Result<Contributors> {
        let git = self.git(id)?;
        let _guard = self.counts.people_locks.wait(id).await;
        let (state, _) = state(&git, false).await?;
        let place = (
            id.to_owned(),
            zone == Zone::fixed(0) || zone == Zone::default(),
        );
        if let Some((counted, clock, people)) = lock(&self.counts.people).get(&place)
            && *counted == state
            && *clock == zone
        {
            return Ok(people.clone());
        }
        let people = git.contributors(zone.clone()).await?;
        lock(&self.counts.people).insert(place, (state, zone, people.clone()));
        Ok(people)
    }

    /// When the user committed something in a project, on any branch, in
    /// seconds. Nothing if Git does not know who the user is.
    pub(super) async fn own_commits(&self, id: &str) -> Result<Times> {
        let git = self.git(id)?;
        let email = git.config("user.email").await?.unwrap_or_default();
        let (tips, _) = state(&git, true).await?;
        let state = format!("{email} {tips}");
        if let Some((counted, own)) = lock(&self.counts.own).get(id)
            && *counted == state
        {
            return Ok(Arc::clone(own));
        }
        let own = Arc::new(git.authored_by(email.trim()).await?);
        lock(&self.counts.own).insert(id.to_owned(), (state, Arc::clone(&own)));
        Ok(own)
    }
}
