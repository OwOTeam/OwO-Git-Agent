//! How much of the disk a project takes up, and what does. Going through all
//! files takes seconds, so the last result is kept to look into its folders.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::storage::{Folder, Level, Space};
use serde::Serialize;

use super::Workspace;
use super::board::now;
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::space::{BigFile, Counter, Disk, Stop};
use crate::true_path::true_path;

/// The project that was counted last. Whoever asks meanwhile waits for it.
pub(super) type LastCount = tokio::sync::Mutex<Option<(String, Arc<Counted>)>>;

pub struct Counted {
    root: Folder,
    view: StorageView,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageView {
    pub counted_at: String,
    pub size: u64,
    pub files: u64,
    pub space: Space,
    pub disk: Option<Disk>,
    /// In the whole project.
    pub largest: Vec<BigFile>,
    /// Further folders of the same repository, which are not in `size`.
    pub worktrees: Vec<Worktree>,
    /// This folder is such a further one, so the history is in another.
    pub history_elsewhere: bool,
    /// Folders that could not be read.
    pub skipped: u64,
    /// The folder of the project itself.
    pub top: Level,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Worktree {
    pub path: String,
    pub size: u64,
    /// What Git ignores there.
    pub ignored: u64,
}

impl Workspace {
    /// Always counts again.
    pub async fn storage(&self, id: &str) -> Result<StorageView> {
        Ok(self.counted(id, true).await?.view.clone())
    }

    /// Looks into one folder, as it was at the last count. Counts first if
    /// that was another project.
    pub async fn storage_folder(&self, id: &str, path: &str) -> Result<Level> {
        let counted = self.counted(id, false).await?;
        let level = counted.root.level(path);
        level.ok_or_else(|| EngineError::new("file_missing", path))
    }

    /// One folder, everything around it, and what can be made again. Counts
    /// again for the project itself, but not for each folder in it.
    pub(super) async fn storage_facts(
        &self,
        id: &str,
        path: &str,
    ) -> Result<(StorageView, Level, Vec<(String, u64)>)> {
        let counted = self.counted(id, path.is_empty()).await?;
        let level = counted.root.level(path);
        let level = level.ok_or_else(|| EngineError::new("file_missing", path))?;
        Ok((counted.view.clone(), level, counted.root.made_again()))
    }

    async fn counted(&self, id: &str, again: bool) -> Result<Arc<Counted>> {
        let git = self.git(id)?;
        let mut last = self.storage.lock().await;
        if let Some((counted, found)) = last.as_ref()
            && counted == id
            && !again
        {
            return Ok(found.clone());
        }
        let found = Arc::new(count(&git).await?);
        *last = Some((id.to_owned(), found.clone()));
        Ok(found)
    }
}

async fn count(git: &Git) -> Result<Counted> {
    let place = git.path().to_path_buf();
    let (root, largest, skipped) = count_folder(git).await?;
    let mut worktrees = Vec::new();
    for folder in git.worktrees().await? {
        // What is inside of the project was counted already.
        if is_inside(&folder, &place) || is_inside(&place, &folder) || !folder.is_dir() {
            continue;
        }
        let (counted, ..) = count_folder(&Git::new(folder.clone())).await?;
        worktrees.push(Worktree {
            path: folder.to_string_lossy().into_owned(),
            size: counted.space.total(),
            ignored: counted.space.ignored,
        });
    }
    worktrees.sort_by_key(|tree| std::cmp::Reverse(tree.size));
    let view = StorageView {
        counted_at: now(),
        size: root.space.total(),
        files: root.files,
        space: root.space,
        disk: Disk::of(&place),
        largest,
        worktrees,
        history_elsewhere: place.join(".git").is_file(),
        skipped,
        top: root.level("").unwrap_or_default(),
    };
    Ok(Counted { root, view })
}

/// Only the sums.
pub(super) async fn space_of(git: &Git) -> Result<Space> {
    Ok(count_folder(git).await?.0.space)
}

async fn count_folder(git: &Git) -> Result<(Folder, Vec<BigFile>, u64)> {
    let kinds = git.kinds().await?;
    let place = git.path().to_path_buf();
    // Ends the thread below when the window is closed: this function is then
    // dropped, and `stop` with it.
    let stop = Stop::default();
    let flag = stop.flag();
    let work = tokio::task::spawn_blocking(move || {
        let mut counter = Counter::new(&kinds, &flag);
        let root = counter.count(&place)?;
        let skipped = counter.skipped;
        Ok::<_, std::io::Error>((root, counter.largest(), skipped))
    });
    let found = work.await.map_err(std::io::Error::other)??;
    drop(stop);
    Ok(found)
}

fn is_inside(path: &Path, folder: &Path) -> bool {
    let real = |path: &Path| true_path(path).unwrap_or_else(|_| PathBuf::from(path));
    real(path).starts_with(real(folder))
}
