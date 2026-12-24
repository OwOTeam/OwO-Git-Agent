//! Further folders of the same repository.

use std::path::PathBuf;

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
}
