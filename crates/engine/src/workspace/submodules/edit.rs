//! Adds a submodule, and gets one from somewhere else. The user has seen which
//! server is contacted. Both end up staged, and the user commits them.

use owo_git_domain::submodule::{Address, Problem, folder_for};
use serde::{Deserialize, Serialize};

use super::change::{own_of, refused};
use super::view::{Facts, look_at};
use crate::error::{EngineError, Result};
use crate::git::{Git, check_version, git_version};
use crate::workspace::Workspace;

/// Where an address leads that the user is typing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// What is contacted in the end.
    pub address: Option<Address>,
    /// What the project says instead, if the settings of the user change it.
    pub written: Option<String>,
    /// On none of the servers that the project itself comes from.
    pub elsewhere: bool,
    pub problem: Option<Problem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSubmodule {
    /// As it is written into the project. It can be a relative one.
    pub url: String,
    /// What was shown for it.
    pub seen: String,
    pub path: String,
    #[serde(default)]
    pub branch: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAddress {
    pub path: String,
    pub url: String,
    pub seen: String,
}

impl Workspace {
    /// Contacts nobody. With `path`, it is for a submodule that is there.
    pub async fn offer_address(&self, id: &str, url: &str, path: Option<&str>) -> Result<Offer> {
        let git = self.git(id)?;
        let own = match path {
            Some(path) => own_of(&look_at(&git, path).await?, &git.path().join(path)),
            None => None,
        };
        let facts = Facts::read(git).await?;
        Ok(match facts.offer(url.trim(), own.as_ref()).await? {
            Ok((whole, address)) => Offer {
                written: (whole != address.url).then_some(whole),
                elsewhere: facts.is_elsewhere(&address),
                address: Some(address),
                problem: None,
            },
            Err(problem) => Offer {
                address: None,
                written: None,
                elsewhere: false,
                problem: Some(problem),
            },
        })
    }

    /// Returns the folder. If something fails, nothing of it is left.
    pub async fn add_submodule(&self, id: &str, new: &NewSubmodule) -> Result<String> {
        let git = self.git(id)?;
        let path = folder_for(&new.path).ok_or_else(|| EngineError::new("bad_path", &new.path))?;
        let branch = new.branch.as_deref().map(str::trim);
        let branch = branch.filter(|name| !name.is_empty());
        if let Some(branch) = branch {
            git.check_followed(branch).await?;
        }
        let url = new.url.trim();
        let whole = seen(&git, url, &new.seen, None).await?;
        check_version(&git_version().await?)?;
        {
            let _guard = self.lock_changes(id).await;
            is_vacant(&git, &path).await?;
            git.submodule_file_is_free().await?;
        }
        {
            // Without the lock for changes: a slow server keeps nobody from working.
            let _remote = self.lock_remote(id).await;
            git.download_new(&whole, &path, branch).await?;
        }
        let _guard = self.lock_changes(id).await;
        let done = take_in(&git, url, &path, branch).await;
        if done.is_err() {
            // Nobody has worked in there yet.
            tokio::fs::remove_dir_all(git.path().join(&path)).await?;
        }
        done.map(|()| path)
    }

    /// Contacts nobody. The commit that is noted stays the same.
    pub async fn change_address(&self, id: &str, new: &NewAddress) -> Result<()> {
        let (git, _guard) = self.git_exclusive(id).await?;
        git.submodule_file_is_free().await?;
        let look = look_at(&git, &new.path).await?;
        // Then it has no entry, or nobody knows which one it is.
        if look.name.is_empty() {
            return Err(refused(look.view.problem.unwrap_or(Problem::NoAddress)));
        }
        let url = new.url.trim();
        let own = own_of(&look, &git.path().join(&new.path));
        let whole = seen(&git, url, &new.seen, own.as_ref()).await?;
        git.declare_address(&look.name, url).await?;
        // Nobody has agreed to one that was never used. The download asks.
        if look.used.is_some() && own.is_some() {
            git.use_address(&look.name, &whole, own.as_ref()).await?;
        }
        Ok(())
    }
}

/// The complete address, if it still leads to where the user was told.
async fn seen(git: &Git, url: &str, shown: &str, own: Option<&Git>) -> Result<String> {
    let facts = Facts::read(git.clone()).await?;
    let (whole, address) = facts.offer(url, own).await?.map_err(refused)?;
    if address.url != shown {
        return Err(EngineError::code("git_state_changed"));
    }
    Ok(whole)
}

/// Whether a new folder can be made there, and Git would see it.
async fn is_vacant(git: &Git, path: &str) -> Result<()> {
    let taken = || EngineError::new("submodule_place_taken", path);
    if git.holds_something(path).await? || git.knows_place(path).await? {
        return Err(taken());
    }
    if git.leaves_out(&git.path().join(path)).await? {
        return Err(EngineError::new("submodule_place_ignored", path));
    }
    Ok(())
}

async fn take_in(git: &Git, url: &str, path: &str, branch: Option<&str>) -> Result<()> {
    let own = Git::new(git.path().join(path));
    if own.head().await.is_none() {
        return Err(EngineError::code("submodule_empty"));
    }
    // Git also takes the name of a tag here.
    if let Some(branch) = branch
        && own.open_branch().await.as_deref() != Some(branch)
    {
        return Err(EngineError::new("submodule_branch_missing", branch));
    }
    git.submodule_file_is_free().await?;
    git.take_in(url, path, branch).await
}
