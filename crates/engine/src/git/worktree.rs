//! Further folders of the same repository.

use std::path::{Path, PathBuf};

use super::Git;
use crate::error::Result;

impl Git {
    /// Folders in which this repository is checked out, the main one first.
    pub async fn worktrees(&self) -> Result<Vec<PathBuf>> {
        let output = self.run(&["worktree", "list", "--porcelain"]).await?;
        let text = String::from_utf8_lossy(&output);
        let folders = text
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "));
        Ok(folders.map(PathBuf::from).collect())
    }

    /// The further folder that somebody at `from` means. Git also takes the end
    /// of its path.
    pub(super) async fn worktree_named(&self, from: &Path, name: &str) -> Result<Option<PathBuf>> {
        let named = real(&self.path().join(from).join(name));
        let known = self.worktrees().await?.into_iter().skip(1);
        let is_it = |folder: &PathBuf| real(folder) == named || folder.ends_with(name);
        Ok(known.into_iter().find(is_it))
    }

    /// Checks out a new branch in a folder of its own, from the last commit.
    pub async fn add_worktree(&self, folder: &Path, branch: &str) -> Result<()> {
        if let Some(parent) = folder.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let folder = folder.to_string_lossy();
        let name = format!("refs/heads/{branch}");
        let existed = self.resolve(&name).await.is_ok();
        let args = ["worktree", "add", "--quiet", "-b", branch, &folder, "HEAD"];
        if let Err(error) = self.run(&args).await {
            // Git makes the branch first, and keeps it when the folder fails.
            if !existed && self.resolve(&name).await.is_ok() {
                self.run(&["branch", "--delete", "--force", "--", branch])
                    .await?;
            }
            return Err(error);
        }
        Ok(())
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
