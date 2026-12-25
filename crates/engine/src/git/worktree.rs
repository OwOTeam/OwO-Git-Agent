//! Further folders of the same repository.

use std::path::{Path, PathBuf};

use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::worktree::{Checkout, parse_checkouts};
use serde::Deserialize;

use super::Git;
use super::branch::check_revision;
use super::inner::own_storage;
use crate::error::{EngineError, Result};

/// What is checked out in a new folder.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "of", rename_all = "snake_case", deny_unknown_fields)]
pub enum Start {
    /// A branch that exists. For `origin/x`, a local branch follows it.
    Branch { name: String, remote: bool },
    /// A new branch. Without a start, from the last commit.
    New { name: String, start: Option<String> },
    /// No branch, just to look at it.
    Commit { commit: String },
}

impl Git {
    /// Folders in which this repository is checked out, the main one first.
    pub async fn checkouts(&self) -> Result<Vec<Checkout>> {
        let args = ["worktree", "list", "--porcelain", "-z"];
        Ok(parse_checkouts(&self.run(&args).await?))
    }

    pub async fn worktrees(&self) -> Result<Vec<PathBuf>> {
        let all = self.checkouts().await?;
        Ok(all.into_iter().map(|one| one.path.into()).collect())
    }

    /// Makes a folder. If that fails, no new branch is left behind.
    pub async fn add_worktree(&self, folder: &Path, start: &Start) -> Result<()> {
        if let Some(parent) = folder.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let folder = folder.to_string_lossy();
        let mut args = vec!["worktree", "add", "--quiet"];
        // The branch that is made on the way, if there is one.
        let mut fresh = None;
        match start {
            Start::New { name, start } => {
                self.check_new_name(name).await?;
                let start = start.as_deref().unwrap_or("HEAD");
                check_revision(start)?;
                fresh = Some(name.as_str());
                // `origin/x` as a start is not what the branch follows.
                args.extend(["--no-track", "-b", name, &folder, start]);
            }
            Start::Branch { name, remote } => {
                check_revision(name)?;
                let local = match name.split_once('/') {
                    Some((_, local)) if *remote => local,
                    _ => name,
                };
                if !remote || self.has_branch(local).await {
                    args.extend(["--no-guess-remote", &folder, local]);
                } else {
                    fresh = Some(local);
                    args.extend(["--track", "-b", local, &folder, name]);
                }
            }
            Start::Commit { commit } => {
                check_revision(commit)?;
                args.extend(["--detach", &folder, commit]);
            }
        }
        let existed = match fresh {
            Some(name) => self.has_branch(name).await,
            None => true,
        };
        let Err(error) = self.run(&args).await else {
            return Ok(());
        };
        // Git makes the branch first, and keeps it when the folder fails.
        if let Some(name) = fresh
            && !existed
            && self.has_branch(name).await
        {
            self.run(&["branch", "--delete", "--force", "--", name])
                .await?;
        }
        Err(error)
    }

    async fn has_branch(&self, name: &str) -> bool {
        self.resolve(&format!("refs/heads/{name}")).await.is_ok()
    }

    /// Deletes such a folder with everything in it. The branch stays.
    pub async fn remove_worktree(&self, folder: &Path) -> Result<()> {
        let known = self.worktrees().await?;
        // Git writes where a folder really is. Ours may lead through a link, as
        // everything in the temporary folder of macOS does.
        let own = real(folder);
        // The first one is the project itself. If Git does not know the folder,
        // there is nothing to do. `git worktree prune` would also forget others,
        // such as one on a stick that is not plugged in.
        if !known.iter().skip(1).any(|other| real(other) == own) {
            return Ok(());
        }
        let folder = folder.to_string_lossy();
        self.run(&["worktree", "remove", "--force", &folder])
            .await?;
        Ok(())
    }

    /// Nobody can delete a locked folder, and Git does not forget it either.
    pub async fn lock_worktree(&self, folder: &Path, reason: &str) -> Result<()> {
        let folder = folder.to_string_lossy();
        self.run(&["worktree", "lock", "--reason", reason, &folder])
            .await?;
        Ok(())
    }

    pub async fn unlock_worktree(&self, folder: &Path) -> Result<()> {
        let folder = folder.to_string_lossy();
        self.run(&["worktree", "unlock", &folder]).await?;
        Ok(())
    }

    /// Commits that no branch, tag or remote has, newest first. They are lost
    /// as soon as nothing is checked out there any more.
    pub async fn only_at(&self, commit: &str, limit: u32) -> Result<Vec<Commit>> {
        check_revision(commit)?;
        let limit = format!("--max-count={limit}");
        let args = [
            "log",
            "-z",
            LOG_FORMAT,
            &limit,
            commit,
            "--not",
            "--branches",
            "--tags",
            "--remotes",
        ];
        Ok(parse_log(&self.run(&args).await?))
    }

    /// Keeps such commits in a backup that comes back as a branch.
    pub async fn keep_commits(&self, name: &str, commit: &str) -> Result<()> {
        // Folders can have names that no branch can have.
        let fits = self.check_new_name(name).await.is_ok();
        let name = if fits { name } else { "from-folder" };
        self.store_backup("delete", name, commit).await
    }

    /// Submodules that were downloaded in this further folder. Their history is
    /// kept with the folder, and goes away with it.
    pub async fn submodules_inside(&self) -> Result<Vec<String>> {
        let place = self.git_dir().await?.join("modules");
        let found = tokio::task::spawn_blocking(move || repositories_in(&place)).await;
        found.map_err(|error| EngineError::new("io_failed", error.to_string()))
    }
}

/// Names of the repositories below a folder, with slashes.
fn repositories_in(place: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut waiting = vec![String::new()];
    while let Some(name) = waiting.pop() {
        let folder = place.join(&name);
        if !name.is_empty() && folder.join("HEAD").is_file() {
            found.push(name);
            continue;
        }
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                let below = entry.file_name().to_string_lossy().into_owned();
                let below = if name.is_empty() {
                    below
                } else {
                    format!("{name}/{below}")
                };
                waiting.push(below);
            }
        }
    }
    found.sort();
    found
}

/// Where the repository of a folder keeps what all of its folders share. Reads
/// only the small files that Git leaves for this.
pub fn shared_storage(folder: &Path) -> Option<PathBuf> {
    let own = own_storage(folder)?;
    let shared = match std::fs::read_to_string(own.join("commondir")) {
        Ok(text) => own.join(text.trim()),
        Err(_) => own,
    };
    shared.canonicalize().ok()
}

/// The folders of a repository that exist, without the main one. Asked for all
/// the time, so it does without starting Git.
pub fn further_folders(shared: &Path) -> Vec<PathBuf> {
    let folder = |entry: std::fs::DirEntry| {
        let text = std::fs::read_to_string(entry.path().join("gitdir")).ok()?;
        // Newer versions of Git can write it relative to this place.
        let file = entry.path().join(text.trim()).canonicalize().ok()?;
        let folder = file.parent()?.to_path_buf();
        // Another repository could be there by now.
        (shared_storage(&folder)? == shared).then_some(folder)
    };
    let entries = std::fs::read_dir(shared.join("worktrees"));
    let mut folders: Vec<PathBuf> = entries
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(folder)
        .collect();
    folders.sort();
    folders
}

/// The branch that is open in a folder.
pub fn branch_in(folder: &Path) -> Option<String> {
    let head = std::fs::read_to_string(own_storage(folder)?.join("HEAD")).ok()?;
    let name = head.trim().strip_prefix("ref: refs/heads/")?;
    // Written there if Git keeps the names in another format.
    (name != ".invalid").then(|| name.to_owned())
}

/// Where a folder really is. It can be gone, and what is above it can still lead
/// through a link.
fn real(path: &Path) -> PathBuf {
    for place in path.ancestors() {
        if let (Ok(whole), Ok(rest)) = (place.canonicalize(), path.strip_prefix(place)) {
            return whole.components().chain(rest.components()).collect();
        }
    }
    path.to_path_buf()
}
