//! Pulls and pushes a project, as the user agreed to it.

use super::{Before, Workspace};
use crate::error::Result;
use crate::git::PushMode;

impl Workspace {
    /// `seen` is the state in which the user agreed, here and below. Then what
    /// was shown is what comes, and not what else is on the remote by now.
    pub async fn pull(&self, id: &str, seen: Option<&str>) -> Result<()> {
        let _remote = self.remote_locks.wait(id).await;
        let (git, _guard) = self.git_exclusive(id).await?;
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
        let _remote = self.remote_locks.wait(id).await;
        let git = self.git(id)?;
        git.is_still(seen).await?;
        self.stop_secrets(id, &Before::Push, accepted).await?;
        git.push(mode).await?;
        self.look_back(id, false);
        Ok(())
    }
}
