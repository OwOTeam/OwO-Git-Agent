//! A folder without Git becomes a project: look first, then `git init`, then
//! what is needed for the first commit.

use std::path::{Path, PathBuf};

use owo_git_domain::model::RepoEntry;
use owo_git_domain::status::ChangeKind;
use owo_git_domain::takeover::{NewFile, Suggestion, suggest_rules};
use serde::Serialize;

use super::{Workspace, without_prefix};
use crate::error::{EngineError, Result};
use crate::git::{Around, Git};
use crate::store::{new_entry, scan_for_repositories};

/// Deeper than any project is usually built.
const DEPTH: usize = 12;

/// What would happen to a folder. Nothing has happened yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outlook {
    pub path: String,
    pub obstacle: Option<Obstacle>,
    /// Suggested name of the first branch.
    pub branch: String,
}

/// Why the folder is better left alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Obstacle {
    /// One of the codes `takeover_…`.
    pub code: &'static str,
    /// The repositories that are in the way.
    pub repositories: Vec<String>,
}

/// What the user decides about before the first commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Preparation {
    /// What is in the `.gitignore` at the top.
    pub rules: String,
    pub suggestions: Vec<Suggestion>,
    /// Everything that would be in the commit now.
    pub files: usize,
    pub size: u64,
    /// Folders with a repository of their own. They are never taken in.
    pub repositories: Vec<String>,
}

impl Workspace {
    /// Changes nothing. To see whether it may write, it makes an empty folder
    /// for a moment.
    pub async fn look_at_folder(&self, folder: &Path) -> Result<Outlook> {
        let path = complete(folder)?;
        Ok(Outlook {
            obstacle: obstacle(&path).await?,
            branch: Git::new(&path).first_branch().await,
            path: path.display().to_string(),
        })
    }

    /// `git init`, and on the list. Looks once more, because the folder may
    /// have changed since the user saw it. Commits nothing.
    pub async fn take_over(&self, folder: &Path, branch: &str) -> Result<RepoEntry> {
        let path = complete(folder)?;
        let _guard = self.lock_changes(&new_entry(&path).id).await;
        if let Some(Obstacle { code, repositories }) = obstacle(&path).await? {
            return Err(EngineError::new(code, repositories.join("\n")));
        }
        let git = Git::new(&path);
        git.init(branch).await?;
        match self.add(&path).await {
            Ok(entry) => Ok(entry),
            // Git refuses folders of another user, also right after `init`.
            Err(error) => {
                git.take_back_init().await?;
                Err(error)
            }
        }
    }

    /// Which rules are missing, and how much would be committed.
    pub async fn prepare_commit(&self, id: &str) -> Result<Preparation> {
        let git = self.git(id)?;
        let status = git.status().await?;
        let (new, known): (Vec<_>, Vec<_>) = status
            .unstaged
            .into_iter()
            .partition(|change| change.kind == ChangeKind::Untracked);
        // Git names a repository in the folder like a folder.
        let (repositories, files): (Vec<String>, Vec<String>) = new
            .into_iter()
            .map(|change| change.path)
            .partition(|path| path.ends_with('/'));
        let staged = status.staged.into_iter();
        let staged: Vec<String> = staged
            .filter(|change| change.kind != ChangeKind::Deleted)
            .map(|change| change.path)
            .collect();
        let known = known.into_iter().map(|change| change.path);
        let known: Vec<String> = known.chain(staged.iter().cloned()).collect();
        let rules = git.project_rules().await?;
        let root = git.path().to_owned();
        // Asking for the size of many files would hold up other requests.
        let counted = tokio::task::spawn_blocking(move || {
            let (new, staged) = (measured(&root, files), measured(&root, staged));
            let size = new.iter().chain(&staged).map(|file| file.size).sum();
            (suggest_rules(&new, &known), new.len() + staged.len(), size)
        });
        let (suggestions, files, size) = counted
            .await
            .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
        Ok(Preparation {
            rules,
            suggestions,
            files,
            size,
            repositories,
        })
    }
}

fn measured(root: &Path, files: Vec<String>) -> Vec<NewFile> {
    let size = |path: &String| std::fs::symlink_metadata(root.join(path)).map(|info| info.len());
    files
        .into_iter()
        .map(|path| NewFile {
            size: size(&path).unwrap_or(0),
            path,
        })
        .collect()
}

/// The folder without links and other detours.
fn complete(folder: &Path) -> Result<PathBuf> {
    let missing = || EngineError::new("folder_missing", folder.display().to_string());
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(missing());
    }
    let path = folder.canonicalize().map_err(|_| missing())?;
    Ok(without_prefix(path))
}

/// The first reason that is found. `path` is complete and without links.
async fn obstacle(path: &Path) -> Result<Option<Obstacle>> {
    let because = |code, repositories: Vec<PathBuf>| {
        let repositories = repositories.iter().map(|path| path.display().to_string());
        Ok(Some(Obstacle {
            code,
            repositories: repositories.collect(),
        }))
    };
    let user = directories::BaseDirs::new();
    let user = user.map(|folders| complete(folders.home_dir()).unwrap_or_default());
    if is_too_wide(path, user.as_deref()) {
        return because("takeover_too_wide", Vec::new());
    }
    match Git::new(path).surroundings().await? {
        Around::Storage => return because("takeover_git_folder", Vec::new()),
        Around::Repository(root) => {
            let root = root.canonicalize().map(without_prefix).unwrap_or(root);
            if root == path {
                return because("takeover_known", vec![root]);
            }
            // Many keep their settings in a repository around everything else.
            if !Git::new(&root).leaves_out(path).await? {
                return because("takeover_inside", vec![root]);
            }
        }
        Around::Nothing => {}
    }
    if path.join(".git").symlink_metadata().is_ok() {
        return because("takeover_broken", Vec::new());
    }
    let folder = path.to_owned();
    let inside = tokio::task::spawn_blocking(move || scan_for_repositories(&folder, DEPTH))
        .await
        .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
    if !inside.is_empty() {
        return because("takeover_contains", inside);
    }
    // Rights are more than what a file says about itself, so it is tried out.
    let trial = tempfile::Builder::new().prefix(".owo-").tempdir_in(path);
    if trial.is_err() {
        return because("takeover_read_only", Vec::new());
    }
    Ok(None)
}

/// A whole disk, the folder of the user, or one that holds it. An empty `user`
/// is not known, and begins with no other folder.
fn is_too_wide(path: &Path, user: Option<&Path>) -> bool {
    path.parent().is_none() || user.is_some_and(|user| user.starts_with(path))
}

#[cfg(test)]
mod tests {
    use super::is_too_wide;
    use std::path::Path;

    #[test]
    fn a_disk_and_the_folder_of_the_user_are_too_wide() {
        let wide = |path: &str| is_too_wide(Path::new(path), Some(Path::new("/home/me")));
        assert!(wide("/") && wide("/home") && wide("/home/me"));
        assert!(!wide("/home/me/notes") && !wide("/home/you") && !wide("/srv"));
        assert!(is_too_wide(Path::new("/"), None));
    }
}
