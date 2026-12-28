//! Bring back just what was discarded, keeping the index and unrelated
//! changes. A full stash apply would include both of those.

use std::collections::HashSet;
use std::path::PathBuf;

use serde::Deserialize;
use tokio::fs;

use super::Git;
use crate::error::{EngineError, Result};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UndoDiscard {
    backup: Option<String>,
    trash: Option<u64>,
    #[serde(default)]
    apply: bool,
}

impl Git {
    /// Git requires a clean working tree to resume a rebase. Only set aside
    /// the reviewed tracked files. Even on failure bring them back, checking
    /// for new edits (for example by a hook) just as for a manual restore.
    pub(super) async fn rebase_staged(&self, keep: &[String]) -> Result<super::Integration> {
        use owo_git_domain::status::ChangeKind;
        let mut paths = Vec::new();
        for file in self.status().await?.unstaged {
            if file.kind == ChangeKind::Untracked {
                continue;
            }
            if !keep.contains(&file.path) {
                return Err(EngineError::new("git_dirty", file.path));
            }
            paths.push(file.path);
        }
        let args = ["rebase", "--continue"];
        if paths.is_empty() {
            return self.advance(&args, &[]).await;
        }
        let backup = self
            .backup_changes()
            .await?
            .ok_or_else(|| EngineError::code("git_dirty"))?;
        let saved = self
            .different_paths(&[&format!("{backup}^2"), &backup])
            .await?;
        if paths.iter().any(|path| !saved.contains(path)) {
            return Err(EngineError::code("git_dirty"));
        }
        self.on_paths(&["restore", "--worktree", "--"], &paths)
            .await?;
        let result = self.advance(&args, &[]).await;
        let undo = UndoDiscard {
            backup: Some(backup),
            trash: None,
            apply: true,
        };
        let blocked = self.undo_discard(&paths, &[], &undo).await?;
        if !blocked.is_empty() {
            return Err(EngineError::new("git_dirty", blocked.join("\n")));
        }
        result
    }

    /// A selected discard has a single parent (the index). Older snapshots
    /// and those taken before a reset are full stashes with two parents.
    async fn discard_base(&self, commit: &str) -> Result<Option<String>> {
        let parents = self.line(&["show", "-s", "--format=%P", commit]).await?;
        Ok((parents.split_whitespace().count() == 1).then_some(parents))
    }

    /// Older backups contain a whole stash. If the index differs from both
    /// sides, applying it can leave some files restored and others in conflict.
    async fn check_snapshot(&self, commit: &str) -> Result<()> {
        let base = format!("{commit}^1");
        let files = self.different_paths(&[&base, commit]).await?;
        let moved = self.different_paths(&["--cached", &base]).await?;
        let differs = self.different_paths(&["--cached", commit]).await?;
        let edited = self.status().await?.unstaged;
        let edited: HashSet<_> = edited.into_iter().map(|one| one.path).collect();
        let mut blocked: Vec<_> = files
            .into_iter()
            .filter(|path| {
                edited.contains(path) || (moved.contains(path) && differs.contains(path))
            })
            .collect();
        if !blocked.is_empty() {
            blocked.sort();
            return Err(EngineError::new("git_would_overwrite", blocked.join("\n")));
        }
        Ok(())
    }

    pub(super) async fn restore_discard(&self, commit: &str, apply: bool) -> Result<bool> {
        let Some(base) = self.discard_base(commit).await? else {
            self.check_snapshot(commit).await?;
            return Ok(false);
        };
        let mut paths: Vec<_> = self
            .different_paths(&[&base, commit])
            .await?
            .into_iter()
            .collect();
        paths.sort();
        let undo = UndoDiscard {
            backup: Some(commit.to_owned()),
            trash: None,
            apply,
        };
        let blocked = self.undo_discard(&paths, &[], &undo).await?;
        if !blocked.is_empty() {
            return Err(EngineError::new("git_would_overwrite", blocked.join("\n")));
        }
        Ok(true)
    }

    /// Returns all overlaps before writing anything. A second check under
    /// the same lock as the write protects edits made during confirmation.
    pub async fn undo_discard(
        &self,
        tracked: &[String],
        untracked: &[String],
        undo: &UndoDiscard,
    ) -> Result<Vec<String>> {
        let mut blocked = Vec::new();
        let commit = undo.backup.as_deref().unwrap_or_default();
        if !tracked.is_empty() {
            let saved = self.backups().await?;
            if !saved
                .iter()
                .any(|b| b.action == "discard" && b.commit == commit)
            {
                return Err(EngineError::code("backup_missing"));
            }
            // Check both versions against the index at discard time.
            let index = self
                .discard_base(commit)
                .await?
                .unwrap_or_else(|| format!("{commit}^2"));
            let changed = self.different_paths(&[&index, commit]).await?;
            let staged = self.different_paths(&["--cached", &index]).await?;
            let working = self.different_paths(&[]).await?;
            for path in tracked {
                let file = self.inside(path)?;
                self.real_folder(path).await?;
                if !changed.contains(path)
                    || staged.contains(path)
                    || working.contains(path)
                    || fs::symlink_metadata(file)
                        .await
                        .is_ok_and(|info| info.is_dir())
                {
                    blocked.push(path.clone());
                }
            }
        }
        let mut moves = Vec::new();
        if !untracked.is_empty() {
            let trash = undo.trash.ok_or_else(|| EngineError::code("bad_request"))?;
            let storage = Git::new(self.git_dir().await?);
            for path in untracked {
                let target = self.inside(path)?;
                self.real_folder(path).await?;
                let relative = format!("owo-trash/{trash}/{path}");
                storage.real_folder(&relative).await?;
                let source = storage.inside(&relative)?;
                if fs::symlink_metadata(&target).await.is_ok() {
                    blocked.push(path.clone());
                } else if fs::symlink_metadata(&source)
                    .await
                    .is_ok_and(|info| info.is_file() || info.is_symlink())
                {
                    moves.push((source, target));
                } else {
                    return Err(EngineError::code("backup_missing"));
                }
            }
        }
        if undo.apply && blocked.is_empty() {
            let source = format!("--source={commit}");
            self.on_paths(&["restore", "--worktree", &source, "--"], tracked)
                .await?;
            for (source, target) in moves {
                restore_new(source, target).await?;
            }
        }
        Ok(blocked)
    }

    async fn different_paths(&self, revisions: &[&str]) -> Result<HashSet<String>> {
        let mut args = vec!["diff", "--no-ext-diff", "--no-renames", "--name-only", "-z"];
        args.extend_from_slice(revisions);
        args.push("--");
        let files = self.run(&args).await?;
        Ok(String::from_utf8_lossy(&files)
            .split_terminator('\0')
            .map(str::to_owned)
            .collect())
    }
}

/// A rename could replace a new file arriving at this name.
async fn restore_new(source: PathBuf, target: PathBuf) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).await?;
    }
    fs::hard_link(&source, &target).await?;
    fs::remove_file(source).await?;
    Ok(())
}
