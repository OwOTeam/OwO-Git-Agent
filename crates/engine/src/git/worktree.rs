//! Further folders of the same repository.

use std::path::{Component, Path, PathBuf};

use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::worktree::{Checkout, parse_checkouts};
use serde::Deserialize;

use super::Git;
use super::branch::check_revision;
use super::inner::own_storage;
use super::submodule_loss::folder_of;
use crate::error::{EngineError, Result};
use crate::true_path::true_path;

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
        let mut all = parse_checkouts(&self.run(&args).await?);
        // For a submodule, Git names the place of its history here.
        if let Some(main) = all.first_mut()
            && !Path::new(&main.path).join(".git").exists()
            && let Some(folder) = folder_of(Path::new(&main.path)).await
        {
            main.path = folder.to_string_lossy().into_owned();
        }
        Ok(all)
    }

    pub async fn worktrees(&self) -> Result<Vec<PathBuf>> {
        let all = self.checkouts().await?;
        Ok(all.into_iter().map(|one| one.path.into()).collect())
    }

    /// The further folder that somebody at `from` means. Git also takes the end
    /// of its path, if there is only one like that.
    pub(super) async fn worktree_named(&self, from: &Path, name: &str) -> Result<Option<PathBuf>> {
        let known = self.worktrees().await?;
        let mut ends = known.iter().filter(|folder| folder.ends_with(name));
        if let (Some(only), None) = (ends.next(), ends.next()) {
            return Ok(Some(only.clone()));
        }
        let named = real(&self.path().join(from).join(name));
        Ok(known.into_iter().find(|folder| real(folder) == named))
    }

    /// The branch that everybody starts from: the one that the remote names, or
    /// else `main` or `master`. `None` if nobody can say.
    pub async fn usual_branch(&self) -> Option<String> {
        let named = [
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ];
        if let Ok(name) = self.line(&named).await {
            return name.strip_prefix("origin/").map(str::to_owned);
        }
        for name in ["main", "master"] {
            if self.resolve(&format!("refs/heads/{name}")).await.is_ok() {
                return Some(name.to_owned());
            }
        }
        None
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

    /// What Git keeps about a further folder, also if that is gone. The history
    /// of its submodules is in there.
    pub fn record_of(&self, folder: &Path) -> Option<PathBuf> {
        let records = shared_storage(self.path())?.join("worktrees");
        let records = std::fs::read_dir(records).ok()?.flatten();
        let mut records = records.map(|entry| entry.path());
        records.find(|record| {
            let file = std::fs::read_to_string(record.join("gitdir")).unwrap_or_default();
            // Newer versions of Git can write it relative to this place.
            let file = straight(&record.join(file.trim()));
            file.parent().is_some_and(|it| real(it) == real(folder))
        })
    }

    /// Takes a further folder that is gone out of the records. If there is one
    /// in its place that lost the link to here, Git refuses. Its files stay.
    pub async fn forget_worktree(&self, folder: &Path) -> Result<()> {
        if folder.symlink_metadata().is_err() {
            return self.remove_worktree(folder).await;
        }
        let missing = || EngineError::new("tree_unknown", folder.display().to_string());
        let record = self.record_of(folder).ok_or_else(missing)?;
        // Git does the same when it deletes a folder itself.
        tokio::fs::remove_dir_all(record).await?;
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
        // One is enough, for example if a submodule goes and comes back.
        let kept = self.backups().await?;
        if kept.iter().any(|backup| backup.commit == commit) {
            return Ok(());
        }
        // Folders can have names that no branch can have.
        let fits = self.check_new_name(name).await.is_ok();
        let name = if fits { name } else { "from-folder" };
        self.store_backup("delete", name, commit).await
    }
}

/// Names of the repositories below a folder, with slashes.
pub(super) fn repositories_in(place: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut waiting = vec![String::new()];
    while let Some(name) = waiting.pop() {
        let folder = place.join(&name);
        if !name.is_empty() && folder.join("HEAD").is_file() {
            // It can have submodules of its own.
            waiting.push(format!("{name}/modules"));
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

/// Where a folder really is. It can be gone, and what is above it can still lead
/// through a link.
pub(super) fn real(path: &Path) -> PathBuf {
    for place in path.ancestors() {
        if let (Ok(whole), Ok(rest)) = (true_path(place), path.strip_prefix(place)) {
            return whole.components().chain(rest.components()).collect();
        }
    }
    path.to_path_buf()
}

/// Without `..`, for a path that may not exist.
pub(super) fn straight(path: &Path) -> PathBuf {
    let mut whole = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                whole.pop();
            }
            Component::CurDir => {}
            part => whole.push(part),
        }
    }
    whole
}

/// Where the repository of a folder keeps what all of its folders share. Reads
/// only the small files that Git leaves for this.
pub fn shared_storage(folder: &Path) -> Option<PathBuf> {
    shared_by(&own_storage(folder)?)
}

/// The same from what belongs to one of the folders alone.
pub fn shared_by(own: &Path) -> Option<PathBuf> {
    let shared = match std::fs::read_to_string(own.join("commondir")) {
        Ok(text) => own.join(text.trim()),
        Err(_) => own.to_owned(),
    };
    true_path(shared).ok()
}

/// The folders of a repository that exist, without the main one. Asked for all
/// the time, so it does without starting Git.
pub fn further_folders(shared: &Path) -> Vec<PathBuf> {
    let folder = |entry: std::fs::DirEntry| {
        let text = std::fs::read_to_string(entry.path().join("gitdir")).ok()?;
        // Newer versions of Git can write it relative to this place.
        let file = true_path(entry.path().join(text.trim())).ok()?;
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
