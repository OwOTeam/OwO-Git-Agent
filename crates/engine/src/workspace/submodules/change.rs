//! Brings submodules to the commit that the project notes. What is in them must
//! not get lost, and only addresses that the user has seen are contacted.

use std::path::Path;
use std::sync::Arc;

use owo_git_domain::submodule::{Problem, Standing};
use owo_git_domain::transfer::{Kind, Step};
use serde::{Deserialize, Serialize};

use super::view::{Look, look_at};
use crate::error::{EngineError, Result};
use crate::git::{Git, Home, check_version, git_version};
use crate::transfer::{Item, Transfer};
use crate::workspace::Workspace;

/// A submodule as the user saw it before agreeing.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    pub path: String,
    pub commit: String,
    /// The address, if its server is asked or if it is a new one.
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Updated {
    pub path: String,
    /// Name of the error. `None` if it is at the noted commit now.
    pub error: Option<&'static str>,
    pub detail: String,
    /// Commits that were on no branch are in a backup of the submodule.
    pub kept: bool,
    /// Submodules of its own. They were not downloaded.
    pub inner: usize,
}

impl Workspace {
    /// One that fails does not stop the others. If anything is different from
    /// what the user saw, nothing happens at all.
    pub async fn update_submodules(&self, id: &str, wanted: &[Wanted]) -> Result<Vec<Updated>> {
        let git = self.git(id)?;
        for one in wanted {
            agreed(&look_at(&git, &one.path).await?, one)?;
        }
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let underway = self.transfers.begin(id, Kind::Submodule, false);
        let transfer = underway.handle();
        let git = git.reporting_to(transfer);
        let mut results = Vec::new();
        let mut first_error = None;
        for (index, one) in wanted.iter().enumerate() {
            transfer.updating(Item {
                number: index + 1,
                count: wanted.len(),
            });
            let done = self.update_submodule(id, &git, one, transfer).await;
            let inner = match &done {
                Ok(_) => {
                    transfer.is_updated();
                    look_at(&git, &one.path)
                        .await
                        .map_or(0, |look| look.view.inner)
                }
                Err(error) => {
                    transfer.has_failed();
                    first_error.get_or_insert_with(|| error.clone());
                    0
                }
            };
            let kept = *done.as_ref().unwrap_or(&false);
            let error = done.err();
            results.push(Updated {
                path: one.path.clone(),
                error: error.as_ref().map(|error| error.code),
                detail: error.map(|error| error.detail).unwrap_or_default(),
                kept,
                inner,
            });
        }
        // The response still carries every result, even if some did not succeed.
        let _ = underway.finish(first_error.map_or(Ok(()), Err));
        Ok(results)
    }

    /// Returns whether there were commits that needed a backup.
    async fn update_submodule(
        &self,
        id: &str,
        git: &Git,
        wanted: &Wanted,
        transfer: &Arc<Transfer>,
    ) -> Result<bool> {
        let folder = git.path().join(&wanted.path);
        let look = {
            let _guard = self.lock_changes(id).await;
            let look = look_at(git, &wanted.path).await?;
            let address = agreed(&look, wanted)?;
            is_free(&look)?;
            if let Some(url) = address {
                let own = own_of(&look, &folder);
                git.use_address(&look.name, &url, own.as_ref()).await?;
            } else {
                // Nobody is contacted. The one of its own history, if it is fine.
                let known = look.used.as_deref();
                let known = known.filter(|_| look.view.address.is_some());
                git.take_up(&look.name, known).await?;
            }
            look
        };
        // Without the lock for changes: a slow server keeps nobody from working.
        if look.view.contact {
            match own_of(&look, &folder) {
                Some(own) => {
                    let _remote = self.lock_remote_in(&folder).await;
                    let own = own.reporting_to(transfer);
                    own.fetch_noted(&wanted.commit).await?;
                    if !own.has_commit(&wanted.commit).await {
                        return Err(EngineError::code("submodule_commit_missing"));
                    }
                }
                None => {
                    check_version(&git_version().await?)?;
                    let _remote = self.lock_remote(id).await;
                    let done = git.download_submodule(&wanted.path).await;
                    self.explain(git, wanted, done).await?;
                }
            }
        }
        git.tell(Step::Files);
        let _guard = self.lock_changes(id).await;
        let look = look_at(git, &wanted.path).await?;
        if look.view.noted.as_ref() != Some(&wanted.commit) {
            return Err(EngineError::code("git_state_changed"));
        }
        if look.view.standing == Standing::Same {
            return Ok(false);
        }
        let _own_guard = self.lock_changes_in(&folder).await;
        is_free(&look)?;
        let kept = match own_of(&look, &folder) {
            Some(own) => keep_lonely(&own, &wanted.path, &wanted.commit).await?,
            None => false,
        };
        git.open_noted(&wanted.path).await?;
        // Git also reports success if it left everything as it was.
        if Git::new(&folder).head().await.as_ref() != Some(&wanted.commit) {
            return Err(EngineError::code("git_state_changed"));
        }
        Ok(kept)
    }

    /// The server can have the submodule, but not the commit. Git does not say
    /// it in a way that a user understands.
    async fn explain(&self, git: &Git, wanted: &Wanted, done: Result<()>) -> Result<()> {
        let Err(error) = done else {
            return Ok(());
        };
        let look = look_at(git, &wanted.path).await?;
        let own = own_of(&look, &git.path().join(&wanted.path));
        match own {
            Some(own) if !own.has_commit(&wanted.commit).await => {
                Err(EngineError::code("submodule_commit_missing"))
            }
            _ => Err(error),
        }
    }
}

/// The submodule itself, if it is on this computer.
pub(super) fn own_of(look: &Look, folder: &Path) -> Option<Git> {
    match &look.home {
        Home::Open => Some(Git::new(folder)),
        Home::Stored(place) => Some(Git::of_history(place)),
        Home::Nowhere | Home::Taken => None,
    }
}

/// Compares with what the user has seen. Returns the address if it has to be
/// written down.
fn agreed(look: &Look, wanted: &Wanted) -> Result<Option<String>> {
    let changed = || EngineError::code("git_state_changed");
    if look.view.noted.as_ref() != Some(&wanted.commit) {
        return Err(changed());
    }
    let is_seen = |shown: &Option<owo_git_domain::submodule::Address>| {
        let shown = shown.as_ref().map(|address| &address.url);
        shown.is_some() && shown == wanted.url.as_ref()
    };
    if is_seen(&look.view.offered) {
        return Ok(look.offered.clone());
    }
    if look.view.problem.is_some() || !look.view.contact {
        return Ok(None);
    }
    if !is_seen(&look.view.address) {
        return Err(changed());
    }
    Ok(look.used.clone())
}

pub(super) fn refused(problem: Problem) -> EngineError {
    let name = serde_json::to_value(problem).unwrap_or_default();
    EngineError::new("submodule_refused", name.as_str().unwrap_or_default())
}

pub(super) fn is_free(look: &Look) -> Result<()> {
    let view = &look.view;
    if let Some(problem) = view.problem {
        return Err(refused(problem));
    }
    if view.standing == Standing::Conflict {
        return Err(EngineError::code("conflicts_left"));
    }
    if view.operation.is_some() {
        return Err(EngineError::code("operation_running"));
    }
    if view.changed > 0 {
        let files = view.changes.join("\n");
        return Err(EngineError::new("submodule_has_changes", files));
    }
    Ok(())
}

/// `commit` opens without a branch. Whatever is open now and on no
/// branch would only be in the log of Git afterwards.
pub(super) async fn keep_lonely(own: &Git, path: &str, commit: &str) -> Result<bool> {
    let Some(open) = own.head().await else {
        return Ok(false);
    };
    let covered = matches!(
        own.standing(commit, &open).await?,
        Standing::Same | Standing::Older { .. }
    );
    if covered || own.only_at(&open, 1).await?.is_empty() {
        return Ok(false);
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    own.keep_commits(name, &open).await?;
    Ok(true)
}
