//! A routed task and its binding live in one atomic file. Older versions
//! only enumerate tasks/<project> and cannot mistake it for a subscription.
use super::{Live, TaskSummary, Workspace, lock};
use crate::{EngineError, Result};
use owo_git_domain::task::Permission;
use std::path::PathBuf;
use std::sync::Arc;

impl Live {
    // Lists poll frequently. Copy neither the step history nor the ledger.
    pub(in crate::workspace) fn summary(&self) -> TaskSummary {
        let opening = lock(&self.opening);
        let task = lock(&self.task);
        let starting = opening.is_some();
        TaskSummary {
            starting,
            branch: task.tree.as_ref().map(|tree| tree.branch.clone()),
            id: task.id.clone(),
            title: task.title.clone(),
            agent: task.agent,
            route: task.route.clone(),
            provider_name: task.provider_name.clone(),
            payer: task.payer,
            bill: task.bill,
            result: task.result,
            state: if starting {
                super::State::Working
            } else {
                task.state
            },
            updated_at: task.updated_at.clone(),
        }
    }
}

impl Workspace {
    /// Latest first.
    pub fn tasks(&self, id: &str) -> Result<Vec<TaskSummary>> {
        let mut tasks = Vec::new();
        let project = self.project(id)?.id;
        for entry in self.task_files(&project) {
            let path = entry?.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            // One damaged file does not hide the others.
            match self.live_task(id, &name) {
                Ok(live) => tasks.push(live.summary()),
                Err(error) => tracing::warn!(%error, "task skipped"),
            }
        }
        tasks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(tasks)
    }

    /// Two agents that change the same files would undo each other's work.
    pub(super) fn is_free(&self, project: &str, permission: Permission) -> Result<()> {
        if permission == Permission::Plan {
            return Ok(());
        }
        let project = self.project(project)?.id;
        // Also those whose check is running.
        let busy = lock(&self.tasks.live).values().any(|live| {
            let task = lock(&live.task);
            task.tree.is_none()
                && task.permission != Permission::Plan
                && task.state.is_active()
                && live.project() == project
        });
        if busy {
            return Err(EngineError::code("task_running"));
        }
        Ok(())
    }

    pub(super) fn task_folder(&self, project: &str, routed: bool) -> PathBuf {
        if routed {
            self.home.data.join("routed-tasks").join(project)
        } else {
            self.tasks.folder.join(project)
        }
    }

    pub(super) fn task_files(
        &self,
        project: &str,
    ) -> impl Iterator<Item = std::io::Result<std::fs::DirEntry>> {
        [false, true].into_iter().flat_map(move |routed| {
            std::fs::read_dir(self.task_folder(project, routed))
                .into_iter()
                .flatten()
        })
    }

    pub(in crate::workspace) fn live_task(&self, id: &str, task: &str) -> Result<Arc<Live>> {
        let project = self.project(id)?.id;
        let unknown = || EngineError::new("unknown_task", task);
        if task.is_empty() || !task.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(unknown());
        }
        let mut all = lock(&self.tasks.live);
        if let Some(live) = all.get(task) {
            return if live.project() == project {
                Ok(Arc::clone(live))
            } else {
                Err(unknown())
            };
        }
        let file = |routed| {
            self.task_folder(&project, routed)
                .join(format!("{task}.json"))
        };
        let routed = file(true).try_exists()?;
        let live = Live::read(file(routed), routed)?.ok_or_else(unknown)?;
        if live.task().id != task {
            return Err(EngineError::code("bad_file"));
        }
        let live = Arc::new(live);
        all.insert(task.to_owned(), Arc::clone(&live));
        Ok(live)
    }
}
