//! What a task changed, and what becomes of it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::diff::FileDiff;
use owo_git_domain::status::FileChange;
use owo_git_domain::submodule::Loss;
use owo_git_domain::task::State;
use serde::{Deserialize, Serialize};

use super::super::trees::TaskMark;
use super::super::{Before, Workspace, lock};
use super::live::{Live, Task, Tree};
use crate::error::{EngineError, Result};
use crate::git::{Git, stamp};
use crate::true_path::real;

/// Names of ignored files that are given to the user.
const MOST_NAMES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskChanges {
    /// The state that was compared. Differences of single files refer to it.
    pub now: String,
    pub files: Vec<FileChange>,
}

/// What the user has seen in the folder of a task and does not need any more.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Agreed {
    /// Other repositories, by their folders.
    pub repositories: Vec<String>,
    /// As they were shown: more commits in one of them are another matter.
    pub submodules: Vec<Loss>,
    /// `IgnoredFiles::state` of what was shown.
    pub ignored: String,
}

/// Files in the folder of its own that a task has, and that Git ignores. They
/// are in no commit and no backup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IgnoredFiles {
    /// The first ones. A folder stands for everything in it.
    pub paths: Vec<String>,
    pub total: usize,
    /// Another one as soon as there are other names. Empty if there are none.
    pub state: String,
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

    /// The same for submodules: their history is in the folder of the task, and
    /// goes with it. What was pushed can be downloaded again.
    pub async fn task_submodules(&self, id: &str, task: &str) -> Result<Vec<Loss>> {
        submodules_in(
            &self.git(&self.project(id)?.id)?,
            &self.open_task(id, task)?,
        )
        .await
    }

    /// The same for files that Git ignores, such as a key somebody has written
    /// down. What can be made again is left out.
    pub async fn task_ignored(&self, id: &str, task: &str) -> Result<IgnoredFiles> {
        ignored_in(self.open_task(id, task)?.tree.as_ref()).await
    }

    /// Takes the result over. In a folder of its own, everything is committed
    /// first; the branch can then be brought in like any other. In the project
    /// itself, the changes are simply there. `agreed` counts for files that Git
    /// ignores, there and in submodules: the user knows that they are lost.
    pub async fn accept_task(
        &self,
        id: &str,
        task: &str,
        message: &str,
        accepted: &[String],
        agreed: &Agreed,
    ) -> Result<Task> {
        let live = self.live_task(id, task)?;
        let id = &live.project();
        let _starting = live.starting.lock().await;
        self.ended_task(id, task)?;
        let task = live.task();
        if task.result.is_some() {
            return Err(EngineError::code("nothing_done"));
        }
        let tree = task.tree.as_ref();
        if let Some(tree) = tree {
            check_lock(&self.git(id)?, tree, &task.id)?;
        }
        // Nobody can agree to lose other repositories and work in submodules:
        // whoever gets the branch would miss them. Asked first, because Git
        // cannot even read the changes next to a repository without a commit.
        let ignored = agreed.submodules.iter();
        let ignored = ignored.filter(|loss| loss.is_ignored_only());
        let agreed = Agreed {
            repositories: Vec::new(),
            submodules: ignored.cloned().collect(),
            ignored: agreed.ignored.clone(),
        };
        nothing_unseen(&self.git(id)?, &task, &agreed).await?;
        let before = Before::Task {
            task: task.id.clone(),
        };
        self.stop_secrets(id, &before, accepted).await?;
        let (git, _guard) = self.git_exclusive(id).await?;
        nothing_unseen(&git, &task, &agreed).await?;
        if let Some(tree) = tree {
            check_lock(&git, tree, &task.id)?;
            let place = Git::new(&tree.folder);
            if place.status().await?.changed_files() > 0 {
                place.stage_all().await?;
                place.commit(message, false).await?;
            }
            remove_tree(&git, tree, &task.id).await?;
        }
        git.let_go(&task.id).await?;
        live.change(|task| task.state = State::Accepted)?;
        Ok(live.task())
    }

    /// Puts everything back to how it was before the task. A backup stays, but
    /// without other repositories in the folder. `agreed` are those of which
    /// the user knows that they are lost.
    pub async fn discard_task(&self, id: &str, task: &str, agreed: &Agreed) -> Result<Task> {
        let live = self.live_task(id, task)?;
        let id = &live.project();
        let _starting = live.starting.lock().await;
        self.ended_task(id, task)?;
        let task = live.task();
        let _slot = self.reserve_folder(
            id,
            task.tree.is_some(),
            owo_git_domain::task::Permission::Manual,
        )?;
        let (git, _guard) = self.git_exclusive(id).await?;
        nothing_unseen(&git, &task, agreed).await?;
        if let Some(tree) = &task.tree {
            check_lock(&git, tree, &task.id)?;
            if tree.folder.is_dir() {
                Git::new(&tree.folder).keep_for_later().await?;
            }
            discard_tree(&git, tree, &task.id).await?;
        } else {
            git.take_back(&task.beginning).await?;
        }
        git.let_go(&task.id).await?;
        live.finish_discard()
    }

    /// Takes a closed task off the list. The conversation stays with the agent.
    pub fn remove_task(&self, id: &str, task: &str) -> Result<()> {
        let live = self.live_task(id, task)?;
        if !live.task().state.is_closed() {
            return Err(EngineError::code("task_open"));
        }
        self.keep_claims(id);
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

    /// The task that a folder was made for and still belongs to. Notes that
    /// cannot be read count too: better leave such a folder alone.
    pub(in super::super) fn task_in(&self, folder: &Path) -> Option<TaskMark> {
        let within = folder.strip_prefix(real(&self.tasks.trees)).ok()?;
        let mut parts = within.iter().map(|part| part.to_string_lossy());
        let (project, short) = (parts.next()?, parts.next()?);
        let notes = self.task_files(&project);
        let names = notes.flatten().map(|note| note.file_name());
        let names = names.filter_map(|name| name.into_string().ok());
        let mut marks = names.filter_map(|name| {
            let task = name.strip_suffix(".json")?;
            if !task.starts_with(&*short) {
                return None;
            }
            let title = match self.live_task(&project, task) {
                Ok(live) => {
                    let task = live.task();
                    if task.state.is_closed() {
                        return None;
                    }
                    Some(task.title)
                }
                Err(_) => None,
            };
            Some(TaskMark { title })
        });
        marks.next()
    }

    /// Undoes the preparations of a task that never began.
    pub(super) async fn forget_task(&self, id: &str, live: &Arc<Live>) -> Result<()> {
        let task = live.task();
        let (git, _guard) = self.git_exclusive(id).await?;
        if let Some(tree) = &task.tree {
            nothing_unseen(&git, &task, &Agreed::default()).await?;
            if tree.folder.try_exists()? {
                let place = Git::new(&tree.folder);
                place.check_beginning(&task.beginning).await?;
            }
            discard_tree(&git, tree, &task.id).await?;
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
            None => self.git(&self.project(id)?.id),
        }
    }
}

async fn others_in(tree: Option<&Tree>) -> Result<Vec<String>> {
    match tree {
        Some(tree) if tree.folder.is_dir() => Git::new(&tree.folder).repositories_noted().await,
        _ => Ok(Vec::new()),
    }
}

async fn submodules_in(git: &Git, task: &Task) -> Result<Vec<Loss>> {
    match &task.tree {
        Some(tree) if tree.folder.is_dir() => {
            let there = Git::new(&tree.folder);
            there.submodule_losses(Some(&task.beginning.files)).await
        }
        Some(tree) => match git.record_of(&tree.folder) {
            Some(record) => git.losses_with_record(&record, &tree.folder).await,
            None => Ok(Vec::new()),
        },
        _ => Ok(Vec::new()),
    }
}

async fn ignored_in(tree: Option<&Tree>) -> Result<IgnoredFiles> {
    let Some(folder) = tree.map(|tree| &tree.folder).filter(|it| it.is_dir()) else {
        return Ok(IgnoredFiles::default());
    };
    let mut paths = Git::new(folder).only_here().await?;
    if paths.is_empty() {
        return Ok(IgnoredFiles::default());
    }
    let state = stamp(&[paths.join("\0").into_bytes()]);
    let total = paths.len();
    paths.truncate(MOST_NAMES);
    Ok(IgnoredFiles {
        paths,
        total,
        state,
    })
}

/// Refuses to go on when something would be lost that the user has not seen.
/// Changes nothing.
async fn nothing_unseen(git: &Git, task: &Task, agreed: &Agreed) -> Result<()> {
    let mut found = others_in(task.tree.as_ref()).await?;
    found.retain(|name| !agreed.repositories.contains(name));
    if !found.is_empty() {
        let names = found.join("\n");
        return Err(EngineError::new("task_holds_repositories", names));
    }
    let mut losses = submodules_in(git, task).await?;
    losses.retain(|loss| !agreed.submodules.contains(loss));
    if !losses.is_empty() {
        let paths: Vec<String> = losses.into_iter().map(|loss| loss.path).collect();
        return Err(EngineError::new("task_holds_submodules", paths.join("\n")));
    }
    let ignored = ignored_in(task.tree.as_ref()).await?;
    if ignored.state != agreed.ignored && ignored.total > 0 {
        let names = ignored.paths.join("\n");
        return Err(EngineError::new("task_holds_ignored", names));
    }
    Ok(())
}

/// Removes what was prepared for a task. Each part for itself: one that cannot
/// be removed must not keep the others.
pub(super) async fn take_back(git: &Git, tree: Option<&Tree>, task: &str) {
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

pub(super) fn lock_reason(task: &str) -> String {
    format!("OwO! routed task {task}")
}

async fn discard_tree(git: &Git, tree: &Tree, task: &str) -> Result<()> {
    remove_tree(git, tree, task).await?;
    if git.branch_names().await?.contains(&tree.branch) {
        git.delete_branch(&tree.branch, true).await?;
    }
    Ok(())
}

// Older versions cannot see routed tasks. A Git lock protects their trees
// even there. Never lift a lock the owner put in place independently.
async fn remove_tree(git: &Git, tree: &Tree, task: &str) -> Result<()> {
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
fn check_lock(git: &Git, tree: &Tree, task: &str) -> Result<bool> {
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
