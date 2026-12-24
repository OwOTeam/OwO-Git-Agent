//! What a task changed, and what becomes of it.

use std::sync::Arc;

use owo_git_domain::diff::FileDiff;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::status::FileChange;
use owo_git_domain::task::State;
use serde::Serialize;

use super::super::{Workspace, lock};
use super::live::{Live, Task};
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

    /// Takes the result over. In a folder of its own, everything is committed
    /// first; the branch can then be brought in like any other. In the project
    /// itself, the changes are simply there.
    pub async fn accept_task(&self, id: &str, task: &str, message: &str) -> Result<Task> {
        let live = self.ended_task(id, task)?;
        let task = live.task();
        let (git, _guard) = self.git_exclusive(id).await?;
        if let Some(tree) = &task.tree {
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

    /// Puts everything back to how it was before the task. A backup stays.
    pub async fn discard_task(&self, id: &str, task: &str) -> Result<Task> {
        let live = self.ended_task(id, task)?;
        let task = live.task();
        let (git, _guard) = self.git_exclusive(id).await?;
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

    /// Undoes the preparations of a task that never began.
    pub(super) async fn forget_task(&self, repo: &RepoEntry, live: &Arc<Live>) -> Result<()> {
        let task = live.task();
        let git = Git::new(&repo.path);
        if let Some(tree) = &task.tree {
            git.remove_worktree(&tree.folder).await?;
            git.delete_branch(&tree.branch, true).await?;
        }
        git.let_go(&task.id).await?;
        live.delete()?;
        lock(&self.tasks.live).remove(&task.id);
        Ok(())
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
