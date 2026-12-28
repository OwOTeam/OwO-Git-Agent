//! A reservation spans the entire preflight, including the tool trial and
//! process handshake. It never holds a synchronous lock across an await.
use super::{Live, Workspace, lock};
use crate::{EngineError, Result};
use owo_git_domain::task::Permission;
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

impl Workspace {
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
