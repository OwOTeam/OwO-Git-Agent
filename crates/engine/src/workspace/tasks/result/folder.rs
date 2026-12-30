//! The folder and the branch that a task has for itself.

use super::super::live::Tree;
use crate::error::{EngineError, Result};
use crate::git::Git;

/// Removes what was prepared for a task. Each part for itself: one that cannot
/// be removed must not keep the others.
pub(in super::super) async fn take_back(git: &Git, tree: Option<&Tree>, task: &str) {
    let mut results = Vec::new();
    if let Some(tree) = tree {
        results.push(remove_tree(git, tree, task).await);
        results.push(git.delete_branch(&tree.branch, true).await);
    }
    results.push(git.let_go(task).await);
    for error in results.into_iter().filter_map(Result::err) {
        tracing::warn!(%error, "left behind by a task that never began");
    }
}

pub(in super::super) fn lock_reason(task: &str) -> String {
    format!("OwO! routed task {task}")
}

pub(super) async fn discard_tree(git: &Git, tree: &Tree, task: &str) -> Result<()> {
    remove_tree(git, tree, task).await?;
    if git.branch_names().await?.contains(&tree.branch) {
        git.delete_branch(&tree.branch, true).await?;
    }
    Ok(())
}

// Older versions cannot see routed tasks. A Git lock protects their trees
// even there. Never lift a lock the owner put in place independently.
pub(super) async fn remove_tree(git: &Git, tree: &Tree, task: &str) -> Result<()> {
    let path = &tree.folder;
    let reason = lock_reason(task);
    let ours = check_lock(git, tree, task)?;
    if ours {
        git.unlock_worktree(path).await?;
    }
    let removed = git.remove_worktree(path).await;
    if removed.is_err() && ours && git.record_of(path).is_some() {
        git.lock_worktree(path, &reason).await?;
    }
    removed
}

// Git records the reason, but no user name. Only our exact marker belongs to us.
pub(super) fn check_lock(git: &Git, tree: &Tree, task: &str) -> Result<bool> {
    let Some(record) = git.record_of(&tree.folder) else {
        return Ok(false);
    };
    let reason = match std::fs::read_to_string(record.join("locked")) {
        Ok(reason) => reason,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    if reason.trim_end_matches(['\r', '\n']) == lock_reason(task) {
        return Ok(true);
    }
    let quote = if cfg!(windows) { "''" } else { "'\\''" };
    let path = tree.folder.to_string_lossy().replace('\'', quote);
    Err(EngineError::new(
        "tree_locked",
        format!("Git · {}\ngit worktree unlock '{}'", reason.trim(), path),
    ))
}
