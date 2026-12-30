//! A reservation spans the entire preflight, including the tool trial and
//! process handshake. It never holds a synchronous lock across an await.
use super::result::take_back;
use super::{Live, Tree, Workspace, lock};
use crate::git::{Beginning, Git, Start, branch_in};
use crate::{EngineError, Result};
use owo_git_domain::batch::Obstacle;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::task::{Permission, branch, is_task_branch};
use std::sync::{Arc, atomic::Ordering};
use tokio_util::sync::CancellationToken;

pub(super) struct Slot<'a>(&'a Workspace, String);
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        lock(&self.0.tasks.reserved).remove(&self.1);
    }
}
struct Opening<'a>(&'a Live);
impl Drop for Opening<'_> {
    fn drop(&mut self) {
        lock(&self.0.opening).take();
    }
}

impl Live {
    pub(super) fn cancel_start(&self) -> bool {
        if let Some(stop) = lock(&self.opening).as_ref() {
            stop.cancel();
            return true;
        }
        false
    }
}

/// Whoever waits looks again. Nothing is wrong with the task itself.
fn outdated() -> EngineError {
    EngineError::code("git_outdated_view")
}

/// What keeps a task from beginning by itself from HEAD of the project.
pub(in crate::workspace) async fn obstacle(git: &Git) -> Result<Option<Obstacle>> {
    if git.operation().await?.is_some() {
        return Ok(Some(Obstacle::Operation));
    }
    let branch = branch_in(git.path());
    let is_task = branch.is_some_and(|name| is_task_branch(&name));
    Ok(is_task.then_some(Obstacle::TaskBranch))
}

/// Whether the project is ready, and HEAD of `place` has these commits.
async fn fits(project: &Git, place: &Git, needs: &[String]) -> Result<()> {
    if obstacle(project).await?.is_some() {
        return Err(outdated());
    }
    for commit in needs {
        if !place.is_in_head(commit).await? {
            return Err(outdated());
        }
    }
    Ok(())
}

impl Workspace {
    /// The folder a task works in, and how everything was before. For `needs`,
    /// see `begin_task_on`.
    pub(super) async fn prepare_place(
        &self,
        repo: &RepoEntry,
        git: &Git,
        own_tree: bool,
        title: &str,
        task_id: &str,
        needs: Option<&[String]>,
    ) -> Result<(Option<Tree>, Beginning)> {
        if let Some(needs) = needs {
            fits(git, git, needs).await?;
        }
        let tree = if own_tree {
            let short: String = task_id.chars().take(8).collect();
            let tree = Tree {
                folder: self.tasks.trees.join(&repo.id).join(short),
                branch: branch(title, task_id),
            };
            let start = Start::New {
                name: tree.branch.clone(),
                start: None,
            };
            git.add_worktree(&tree.folder, &start).await?;
            self.link_skill_pack(repo, &tree.folder).await;
            Some(tree)
        } else {
            None
        };
        let place = tree
            .as_ref()
            .map_or_else(|| git.clone(), |tree| Git::new(&tree.folder));
        let begun = async {
            if let Some(needs) = needs {
                // The user can switch in a terminal between two commands. The
                // new folder says from where it was really made.
                fits(git, &place, needs).await?;
            }
            place.begin(task_id).await
        };
        match begun.await {
            Ok(beginning) => Ok((tree, beginning)),
            Err(error) => {
                take_back(git, tree.as_ref(), task_id).await;
                Err(error)
            }
        }
    }

    pub(super) fn reserve_folder(
        &self,
        project: &str,
        tree: bool,
        permission: Permission,
    ) -> Result<Option<Slot<'_>>> {
        if tree || permission == Permission::Plan {
            return Ok(None);
        }
        let mut reserved = lock(&self.tasks.reserved);
        self.is_free(project, permission)?;
        if !reserved.insert(project.to_owned()) {
            return Err(EngineError::code("task_running"));
        }
        Ok(Some(Slot(self, project.to_owned())))
    }

    /// Goes on with a task that has ended its turn.
    pub async fn say_to_task(
        self: &Arc<Self>,
        id: &str,
        task: &str,
        text: &str,
    ) -> Result<super::Task> {
        self.say_to_seen_task(id, task, text, None).await
    }

    /// The selection may have changed in another window since the preview.
    pub async fn say_to_seen_task(
        self: &Arc<Self>,
        id: &str,
        task: &str,
        text: &str,
        seen: Option<&str>,
    ) -> Result<super::Task> {
        let text = super::checked(text)?;
        let repo = self.project(id)?;
        let live = self.live_task(id, task)?;
        let _starting = live
            .starting
            .try_lock()
            .map_err(|_| EngineError::code("task_running"))?;
        let now = live.task();
        if now.state.is_closed() {
            return Err(EngineError::code("task_closed"));
        }
        if now.state.is_active() {
            return Err(EngineError::code("task_running"));
        }
        let _slot = self.reserve_folder(&repo.id, now.tree.is_some(), now.permission)?;
        live.stop_requested.store(false, Ordering::Release);
        let stop = CancellationToken::new();
        *lock(&live.opening) = Some(stop.clone());
        let _pending = Opening(&live);
        let begin = async {
            self.review_resume(&repo, &now, seen).await?;
            if now.route.is_none() {
                self.may_see(&repo, now.agent)?;
                self.before_task(now.agent).await?;
            }
            self.run_task(&repo, &live, text).await
        };
        let result = tokio::select! {
            biased;
            ()=stop.cancelled()=>Err(EngineError::code("cancelled")),
            result=begin=>result,
        };
        drop(_pending);
        if let Err(error) = result {
            // Nothing is published until the process has accepted the order.
            if live.task() != now {
                live.restore(now)?;
            }
            return Err(error);
        }
        Ok(live.task())
    }
}
