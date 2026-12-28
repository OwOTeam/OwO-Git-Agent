//! Reserve the main folder until a turn is active or undo has finished.
use super::{Workspace, lock};
use crate::{EngineError, Result};
use owo_git_domain::task::Permission;

pub(super) struct Slot<'a>(&'a Workspace, String);
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        lock(&self.0.tasks.reserved).remove(&self.1);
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
        let project = self.project(project)?.id;
        let mut reserved = lock(&self.tasks.reserved);
        let folder = self.tasks.folder.join(&project);
        // Include tasks whose agent has finished but whose check is running.
        let busy = lock(&self.tasks.live).values().any(|live| {
            let task = lock(&live.task);
            task.tree.is_none()
                && task.permission != Permission::Plan
                && task.state.is_active()
                && live.is_in(&folder)
        });
        if busy || !reserved.insert(project.clone()) {
            return Err(EngineError::code("task_running"));
        }
        Ok(Some(Slot(self, project)))
    }
}
