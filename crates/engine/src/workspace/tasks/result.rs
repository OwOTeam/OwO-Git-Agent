//! What a task changed, and what becomes of it.

use std::path::PathBuf;
use std::sync::Arc;

use owo_git_domain::diff::FileDiff;
use owo_git_domain::status::FileChange;
use owo_git_domain::task::State;
use serde::Serialize;

use super::super::{Before, Workspace, lock};
use super::live::{Live, Task, Tree};
use crate::error::{EngineError, Result};
use crate::git::Git;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskChanges {
    /// The state that was compared. Differences of single files refer to it.
    pub now: String,
    pub files: Vec<FileChange>,
}

impl Workspace {
    pub async fn task_changes(&self, id: &str, task: &str) -> Result<TaskChanges> {
        let task = self.open_task(id, task)?;
        let git = self.place_of(id, &task)?;
        let now = git.snapshot().await?;
        let files = git.changed_between(&task.beginning.files, &now).await?;
        Ok(TaskChanges { now, files })
    }

    pub async fn task_diff(
        &self,
        id: &str,
        task: &str,
        now: &str,
        path: &str,
        old_path: Option<&str>,
    ) -> Result<FileDiff> {
        let task = self.open_task(id, task)?;
        let git = self.place_of(id, &task)?;
        git.diff_between(&task.beginning.files, now, path, old_path)
            .await
    }

    /// Other repositories in the folder of its own that a task has. They would
    /// go with the folder, and neither the branch nor the backup has them.
    pub async fn task_repositories(&self, id: &str, task: &str) -> Result<Vec<String>> {
        others_in(self.open_task(id, task)?.tree.as_ref()).await
    }

    /// Takes the result over. In a folder of its own, everything is committed
    /// first; the branch can then be brought in like any other. In the project
    /// itself, the changes are simply there.
    pub async fn accept_task(
        &self,
        id: &str,
        task: &str,
        message: &str,
        accepted: &[String],
    ) -> Result<Task> {
        let live = self.ended_task(id, task)?;
        let task = live.task();
        let tree = task.tree.as_ref();
        // There is no way to agree to this: whoever gets the branch would find
        // an empty folder. Asked first, because Git cannot even read the
        // changes next to a repository without a commit.
        nothing_unseen(tree, &[]).await?;
        let before = Before::Task {
            task: task.id.clone(),
        };
        self.stop_secrets(id, &before, accepted).await?;
        let (git, _guard) = self.git_exclusive(id).await?;
        nothing_unseen(tree, &[]).await?;
        if let Some(tree) = tree {
            let place = Git::new(&tree.folder);
            if place.status().await?.changed_files() > 0 {
                place.stage_all().await?;
                place.commit(message, false).await?;
            }
            git.remove_worktree(&tree.folder).await?;
        }
        git.let_go(&task.id).await?;
        live.change(|task| task.state = State::Accepted)?;
        Ok(live.task())
    }

    /// Puts everything back to how it was before the task. A backup stays, but
    /// without other repositories in the folder. `agreed` are those of which
    /// the user knows that they are lost.
    pub async fn discard_task(&self, id: &str, task: &str, agreed: &[String]) -> Result<Task> {
        let live = self.ended_task(id, task)?;
        let task = live.task();
        let (git, _guard) = self.git_exclusive(id).await?;
        nothing_unseen(task.tree.as_ref(), agreed).await?;
        if let Some(tree) = &task.tree {
            if tree.folder.is_dir() {
                Git::new(&tree.folder).keep_for_later().await?;
            }
            git.remove_worktree(&tree.folder).await?;
            git.delete_branch(&tree.branch, true).await?;
        } else {
            git.take_back(&task.beginning).await?;
        }
        git.let_go(&task.id).await?;
        live.change(|task| task.state = State::Discarded)?;
        Ok(live.task())
    }

    /// Takes a closed task off the list. The conversation stays with the agent.
    pub fn remove_task(&self, id: &str, task: &str) -> Result<()> {
        let live = self.live_task(id, task)?;
        if !live.task().state.is_closed() {
            return Err(EngineError::code("task_open"));
        }
        live.delete()?;
        lock(&self.tasks.live).remove(task);
        Ok(())
    }

    /// The folder of its own that a task works in, if it has one.
    pub(in super::super) fn task_tree(&self, id: &str, task: &str) -> Result<Option<PathBuf>> {
        let tree = self.live_task(id, task)?.task().tree;
        Ok(tree
            .map(|tree| tree.folder)
            .filter(|folder| folder.is_dir()))
    }

    /// Undoes the preparations of a task that never began.
    pub(super) async fn forget_task(&self, id: &str, live: &Arc<Live>) -> Result<()> {
        let task = live.task();
        lock(&self.tasks.live).remove(&task.id);
        let (git, _guard) = self.git_exclusive(id).await?;
        take_back(&git, task.tree.as_ref(), &task.id).await;
        live.delete()
    }

    fn open_task(&self, id: &str, task: &str) -> Result<Task> {
        let task = self.live_task(id, task)?.task();
        if task.state.is_closed() {
            return Err(EngineError::code("task_closed"));
        }
        Ok(task)
    }

    fn ended_task(&self, id: &str, task: &str) -> Result<Arc<Live>> {
        let live = self.live_task(id, task)?;
        let state = live.task().state;
        if state.is_active() {
            return Err(EngineError::code("task_running"));
        }
        if state.is_closed() {
            return Err(EngineError::code("task_closed"));
        }
        Ok(live)
    }

    fn place_of(&self, id: &str, task: &Task) -> Result<Git> {
        match &task.tree {
            Some(tree) => Ok(Git::new(&tree.folder)),
            None => self.git(id),
        }
    }
}

async fn others_in(tree: Option<&Tree>) -> Result<Vec<String>> {
    match tree {
        Some(tree) if tree.folder.is_dir() => Git::new(&tree.folder).repositories_noted().await,
        _ => Ok(Vec::new()),
    }
}

/// Refuses to go on when a repository would be lost that the user has not
/// seen. Changes nothing.
async fn nothing_unseen(tree: Option<&Tree>, agreed: &[String]) -> Result<()> {
    let mut found = others_in(tree).await?;
    found.retain(|name| !agreed.contains(name));
    if found.is_empty() {
        return Ok(());
    }
    Err(EngineError::new(
        "task_holds_repositories",
        found.join("\n"),
    ))
}

/// Removes what was prepared for a task. Each part for itself: one that cannot
/// be removed must not keep the others.
pub(super) async fn take_back(git: &Git, tree: Option<&Tree>, task: &str) {
    let mut results = Vec::new();
    if let Some(tree) = tree {
        results.push(git.remove_worktree(&tree.folder).await);
        results.push(git.delete_branch(&tree.branch, true).await);
    }
    results.push(git.let_go(task).await);
    for error in results.into_iter().filter_map(Result::err) {
        tracing::warn!(%error, "left behind by a task that never began");
    }
}
