//! Everything that is worked out from the records of agents and asked for again
//! and again: the desks, the lists of conversations and the lamps. For a moment,
//! each of them needs much memory. So all of them run on one thread, which has
//! that memory once ([`crate::one_thread`]).
//!
//! What they do is in `desks.rs`, `work.rs`, `bonds.rs` and `lamps.rs`.

use std::sync::Arc;

use owo_git_domain::board::Agent;

use super::{DeskPage, DesksView, Lately, ProjectLamp, Timeline, WorkPage, WorkView, Workspace};
use crate::error::Result;

impl Workspace {
    /// Everybody who was at work since a moment.
    pub async fn desks(self: &Arc<Self>, id: &str, since: &str) -> Result<DesksView> {
        let (own, id, since) = (self.clone(), id.to_owned(), since.to_owned());
        let work = async move { own.read_desks(&id, &since).await };
        self.records.run(work).await
    }

    /// What was said at one of them since a moment.
    pub async fn desk(
        self: &Arc<Self>,
        id: &str,
        agent: Agent,
        actor: &str,
        since: &str,
    ) -> Result<DeskPage> {
        let (own, id) = (self.clone(), id.to_owned());
        let (actor, since) = (actor.to_owned(), since.to_owned());
        let work = async move { own.read_desk(&id, agent, &actor, &since).await };
        self.records.run(work).await
    }

    /// Who worked in the project lately.
    pub async fn work(self: &Arc<Self>, id: &str, lately: Lately) -> Result<WorkView> {
        let (own, id) = (self.clone(), id.to_owned());
        let work = async move { own.read_work(&id, lately).await };
        self.records.run(work).await
    }

    /// What one of them did, up to `limit` acts. With `since`, only what
    /// happened or ended later, and what still runs.
    pub async fn work_of(
        self: &Arc<Self>,
        id: &str,
        agent: Agent,
        actor: &str,
        since: Option<&str>,
        limit: usize,
    ) -> Result<WorkPage> {
        let (own, id) = (self.clone(), id.to_owned());
        let (actor, since) = (actor.to_owned(), since.map(str::to_owned));
        let work = async move {
            let since = since.as_deref();
            own.read_work_of(&id, agent, &actor, since, limit).await
        };
        self.records.run(work).await
    }

    /// When the conversations were at work, and when two of them clashed.
    pub async fn timeline(self: &Arc<Self>, id: &str, lately: Lately) -> Result<Timeline> {
        let (own, id) = (self.clone(), id.to_owned());
        let work = async move { own.read_timeline(&id, lately).await };
        self.records.run(work).await
    }

    /// Projects without a lamp are not in here.
    pub async fn lamps(self: &Arc<Self>) -> Result<Vec<ProjectLamp>> {
        let own = self.clone();
        let work = async move { own.read_lamps().await };
        self.records.run(work).await
    }
}
