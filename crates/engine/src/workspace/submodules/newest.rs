//! Goes to the newest commit on the server instead of the noted one. The user
//! sees the commits in between first, and commits the change afterwards.

use owo_git_domain::history::Commit;
use owo_git_domain::submodule::Standing;
use serde::{Deserialize, Serialize};

use super::change::{is_free, keep_lonely, refused};
use super::view::{Facts, look_at};
use crate::error::{EngineError, Result};
use crate::git::{Git, Home};
use crate::workspace::Workspace;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Newest {
    pub branch: String,
    pub commit: String,
    /// Open now.
    pub open: String,
    /// Where the newest one is, seen from the open one.
    pub standing: Standing,
    /// The newest commits that would come along.
    pub more: Vec<Commit>,
    /// The newest ones that would not be part of it any more.
    pub gone: Vec<Commit>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Advance {
    pub path: String,
    /// What the user saw.
    pub from: String,
    pub to: String,
}

impl Workspace {
    /// Asks the server that the user has agreed to. Changes no files.
    pub async fn newest_of(&self, id: &str, path: &str, url: &str) -> Result<Newest> {
        let git = self.git(id)?;
        let look = look_at(&git, path).await?;
        if let Some(problem) = look.view.problem {
            return Err(refused(problem));
        }
        let shown = look
            .view
            .address
            .as_ref()
            .map(|address| address.url.as_str());
        if look.home != Home::Open || look.view.offered.is_some() || shown != Some(url) {
            return Err(EngineError::code("git_state_changed"));
        }
        let facts = Facts::read(git.clone()).await?;
        let branch = match facts.followed(path) {
            Some(".") => git.open_branch().await,
            branch => branch.map(str::to_owned),
        };
        let folder = git.path().join(path);
        let own = Git::new(&folder);
        let _remote = self.lock_remote_in(&folder).await;
        let (branch, commit) = own.newest(branch.as_deref()).await?;
        let open = own.head().await;
        let open = open.ok_or_else(|| EngineError::code("git_state_changed"))?;
        let standing = own.standing(&open, &commit).await?;
        let (more, gone) = own.between(&open, &commit).await?;
        Ok(Newest {
            branch,
            commit,
            open,
            standing,
            more,
            gone,
        })
    }

    /// Returns whether there were commits that needed a backup.
    pub async fn advance_submodule(&self, id: &str, wanted: &Advance) -> Result<bool> {
        let (git, _guard) = self.git_exclusive(id).await?;
        let look = look_at(&git, &wanted.path).await?;
        if look.home != Home::Open || look.view.open.as_ref() != Some(&wanted.from) {
            return Err(EngineError::code("git_state_changed"));
        }
        let folder = git.path().join(&wanted.path);
        let _own_guard = self.lock_changes_in(&folder).await;
        is_free(&look)?;
        let own = Git::new(&folder);
        if !own.has_commit(&wanted.to).await {
            return Err(EngineError::code("submodule_commit_missing"));
        }
        let kept = keep_lonely(&own, &wanted.path, &wanted.to).await?;
        own.open_commit(&wanted.to).await?;
        // Otherwise it would look like one that has to follow the project.
        let now = own.head().await;
        let now = now.ok_or_else(|| EngineError::code("git_state_changed"))?;
        git.note_commit(&wanted.path, &now).await?;
        Ok(kept)
    }
}
