//! Pulls and pushes a project, as the user agreed to it.

use std::sync::Arc;

use owo_git_domain::transfer::{Kind, Step};

use super::{Before, Workspace};
use crate::error::Result;
use crate::git::PushMode;
use crate::transfer::Transfer;

impl Workspace {
    /// `seen` is the state in which the user agreed, here and below. Then what
    /// was shown is what comes, and not what else is on the remote by now.
    pub async fn pull(&self, id: &str, seen: Option<&str>) -> Result<()> {
        let underway = self.transfers.begin(id, Kind::Pull, false);
        let result = self.pull_for(id, seen, underway.handle()).await;
        underway.finish(result)
    }

    async fn pull_for(&self, id: &str, seen: Option<&str>, transfer: &Arc<Transfer>) -> Result<()> {
        let turn = async {
            let remote = self.lock_remote(id).await;
            Ok((remote, self.git_exclusive(id).await?))
        };
        let (_remote, (git, _guard)) = transfer.unless_stopped(turn).await?;
        let git = git.reporting_to(transfer);
        if seen.is_none() {
            return git.pull().await;
        }
        git.is_still(seen).await?;
        git.forward().await
    }

    /// `accepted` holds the findings the user has seen and wants to push anyway.
    pub async fn push(
        &self,
        id: &str,
        mode: PushMode,
        accepted: &[String],
        seen: Option<&str>,
    ) -> Result<()> {
        let underway = self.transfers.begin(id, Kind::Push, false);
        let transfer = underway.handle();
        let result = async {
            let turn = self.git_with_remote(id);
            let (git, _remote) = transfer.unless_stopped(turn).await?;
            let git = git.reporting_to(transfer);
            git.tell(Step::Checking);
            git.is_still(seen).await?;
            let before = Before::Push;
            let check = self.stop_secrets(id, &before, accepted);
            transfer.unless_stopped(check).await?;
            git.push(mode).await?;
            self.look_back(id, false);
            Ok(())
        };
        let result = result.await;
        underway.finish(result)
    }
}
