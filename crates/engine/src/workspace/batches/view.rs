//! A batch for the interface: what the user has written, and how it stands.

use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::batch::{Batch, Behind, Item, Known, Phase, Standing};
use owo_git_domain::task::{Permission, State};
use serde::Serialize;

use super::super::Workspace;
use super::shown;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BatchView {
    pub id: String,
    pub version: u64,
    /// For reading, like `request_shown`.
    pub title: String,
    /// As it was written.
    pub request: String,
    pub request_shown: String,
    pub permission: Permission,
    pub push: bool,
    pub at_once: u32,
    pub phase: Phase,
    pub items: Vec<ItemView>,
    /// An order that comes from the files, not from the user.
    pub behind: Vec<Behind>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemView {
    /// As it was written, to be edited and sent back.
    pub item: Item,
    pub shown: Shown,
    pub standing: Standing,
    /// What it works with, settled when it was started.
    pub model: Option<AgentModel>,
    /// `None` if there is none yet, or if it was removed.
    pub task: Option<TaskLine>,
    /// Accepted, and what the project has to get.
    pub commit: Option<String>,
}

/// The same words with a sign for every hidden letter, and without secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub title: String,
    pub what: String,
    pub done_when: String,
    pub files: Vec<String>,
    pub why: String,
    pub check: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskLine {
    pub id: String,
    pub title: String,
    pub state: State,
    pub branch: Option<String>,
}

impl Workspace {
    pub(super) fn view_of(&self, project: &str, batch: &Batch, seen: &Known) -> BatchView {
        let (known, mut tasks) = self.known(project, batch, seen);
        let mut standings = batch.standings(&known);
        let items = batch.items.iter().map(|item| {
            let course = batch.courses.get(&item.id);
            let taken = course.and_then(|course| course.taken.as_ref());
            ItemView {
                shown: Shown {
                    title: shown(&item.title),
                    what: shown(&item.what),
                    done_when: shown(&item.done_when),
                    files: item.files.iter().map(|file| shown(file)).collect(),
                    why: shown(&item.why),
                    check: item.check.as_ref().map(|check| shown(&check.command)),
                },
                standing: standings.remove(&item.id).unwrap_or(Standing::Open),
                model: course.and_then(|course| Some(course.fixed.as_ref()?.model.clone())),
                task: tasks.remove(&item.id).map(|task| TaskLine {
                    id: task.id,
                    title: shown(&task.title),
                    state: task.state,
                    branch: task.branch,
                }),
                commit: taken.and_then(|taken| taken.commit.clone()),
                item: item.clone(),
            }
        });
        let mut behind = batch.behind();
        for one in &mut behind {
            one.path = shown(&one.path);
        }
        BatchView {
            id: batch.id.clone(),
            version: batch.version,
            title: shown(&batch.title),
            request: batch.request.clone(),
            request_shown: shown(&batch.request),
            permission: batch.permission,
            push: batch.push,
            at_once: batch.at_once,
            phase: batch.phase,
            items: items.collect(),
            behind,
            created_at: batch.created_at.clone(),
            updated_at: batch.updated_at.clone(),
        }
    }
}
