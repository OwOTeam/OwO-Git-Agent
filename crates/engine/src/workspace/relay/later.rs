//! Tasks that begin some time after the user has agreed, one after the other.
//! What was agreed is kept as the receipts of the preview, never as a key.
use super::{Destination, TaskRoute, Workspace, keyed, tries::will_try};
use crate::{EngineError, Result};
use owo_git_domain::model::RepoEntry;
use owo_git_domain::task::Permission;

fn changed() -> EngineError {
    EngineError::code("relay_choice_changed")
}

impl Workspace {
    /// The receipts that count from now on: the one the user has seen, and the
    /// same without a trial, which costs less than they have agreed to.
    pub(in crate::workspace) async fn agreed_receipts(
        &self,
        repo: &RepoEntry,
        route: &TaskRoute,
        permission: Permission,
        seen: Option<&str>,
    ) -> Result<Vec<String>> {
        let seen = seen.ok_or_else(changed)?;
        let now = self.receipts(repo, route, permission).await?;
        if !keyed::same(seen, &now.0) {
            return Err(changed());
        }
        Ok(vec![now.0, now.1])
    }

    /// The receipt of this moment, if the user has agreed to it before.
    pub(in crate::workspace) async fn receipt_now(
        &self,
        repo: &RepoEntry,
        route: &TaskRoute,
        permission: Permission,
        agreed: &[String],
    ) -> Result<String> {
        let (now, _) = self.receipts(repo, route, permission).await?;
        if !agreed.iter().any(|one| keyed::same(one, &now)) {
            return Err(changed());
        }
        Ok(now)
    }

    /// As it is now, and without a trial.
    async fn receipts(
        &self,
        repo: &RepoEntry,
        route: &TaskRoute,
        permission: Permission,
    ) -> Result<(String, String)> {
        let (target, binding) = self.selection(repo, route, permission, None).await?;
        let trial = self.tries.get(&Destination::from(&target));
        let receipt = |tries| binding.seen(&repo.id, permission, tries);
        Ok((receipt(will_try(trial.as_ref())), receipt(false)))
    }
}
