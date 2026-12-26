//! What is going on in the folders of a repository.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::history::Branch;
use owo_git_domain::worktree::{Checkout, folder_name};
use serde::Serialize;
use tokio::sync::Semaphore;

use super::TaskMark;
use crate::error::{EngineError, Result};
use crate::git::{Git, OperationKind};
use crate::store::new_entry;
use crate::true_path::real;
use crate::workspace::{PARALLEL_CHECKS, Workspace, storage};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeView {
    pub id: String,
    pub path: String,
    pub name: String,
    /// The folder in which the repository was made.
    pub main: bool,
    /// Only the history is there, and no files.
    pub bare: bool,
    /// It is in the list of projects by itself.
    pub listed: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    /// Protected from deletion. The reason can be empty.
    pub locked: Option<String>,
    /// The folder is gone, and only Git still remembers it.
    pub missing: bool,
    /// There is a folder in its place, but it has lost the link to here.
    pub loose: bool,
    /// Made for a task of an agent, which also takes it away.
    pub task: Option<TaskMark>,
    /// Files with changes. `None` if nobody can tell.
    pub changed: Option<usize>,
    pub operation: Option<OperationKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeSize {
    pub size: u64,
    /// What Git ignores there.
    pub ignored: u64,
}

/// A branch, and where else it is open. Git opens it in one folder only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BranchView {
    #[serde(flatten)]
    pub branch: Branch,
    pub elsewhere: Option<Elsewhere>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Elsewhere {
    pub id: String,
    pub path: String,
    /// The folder is gone, and only Git still remembers it.
    pub missing: bool,
}

impl Workspace {
    /// The main folder first.
    pub async fn trees(&self, id: &str) -> Result<Vec<TreeView>> {
        let repos = self.repos();
        let limit = Arc::new(Semaphore::new(PARALLEL_CHECKS));
        let mut looks = Vec::new();
        let all = self.git(id)?.checkouts().await?;
        for (at, one) in all.into_iter().enumerate() {
            let place = real(Path::new(&one.path));
            let entry = new_entry(&place);
            let view = TreeView {
                listed: repos.iter().any(|repo| repo.id == entry.id),
                id: entry.id,
                path: entry.path,
                name: entry.name,
                main: at == 0,
                bare: one.bare,
                missing: one.lost || !place.is_dir(),
                loose: one.lost && place.is_dir(),
                task: self.task_in(&place),
                branch: one.branch,
                head: one.head,
                locked: one.locked,
                changed: None,
                operation: None,
            };
            let limit = Arc::clone(&limit);
            looks.push(tokio::spawn(async move {
                let _permit = limit.acquire_owned().await;
                look_at(view).await
            }));
        }
        let mut trees = Vec::new();
        for look in looks {
            trees.extend(look.await.ok());
        }
        Ok(trees)
    }

    /// Goes through all of its files, so it takes a while.
    pub async fn tree_size(&self, id: &str, tree: &str) -> Result<TreeSize> {
        let found = find_tree(&self.git(id)?, tree).await?;
        let space = storage::space_of(&Git::new(found.place)).await?;
        Ok(TreeSize {
            size: space.total(),
            ignored: space.ignored,
        })
    }

    /// A folder for this branch that does not exist yet, next to the project.
    pub async fn suggest_tree(&self, id: &str, branch: &str) -> Result<String> {
        let git = self.git(id)?;
        let all = git.checkouts().await?;
        let main = all.first().map(|one| real(Path::new(&one.path)));
        let main = main.unwrap_or_else(|| git.path().to_owned());
        let project = new_entry(&main).name;
        let name = folder_name(project.trim_end_matches(".git"), branch);
        let beside = main.parent().unwrap_or(&main);
        let more = (2..).map(|number| format!("{name}-{number}"));
        let mut names = std::iter::once(name.clone()).chain(more);
        let free = names.find(|name| beside.join(name).symlink_metadata().is_err());
        Ok(beside.join(free.unwrap_or(name)).display().to_string())
    }

    pub async fn branches(&self, id: &str) -> Result<Vec<BranchView>> {
        let git = self.git(id)?;
        let branches = git.branches().await?;
        // Without this, the branches are still worth showing.
        let folders = git.checkouts().await.unwrap_or_default();
        let folders = folders.into_iter().filter_map(|one| {
            let entry = new_entry(&real(Path::new(&one.path)));
            let place = Elsewhere {
                missing: !Path::new(&entry.path).is_dir(),
                id: entry.id,
                path: entry.path,
            };
            Some((one.branch?, place)).filter(|(_, place)| Path::new(&place.path) != git.path())
        });
        let folders: Vec<(String, Elsewhere)> = folders.collect();
        let views = branches.into_iter().map(|branch| {
            let mut open = folders.iter();
            let open =
                open.find(|(name, _)| !branch.remote && !branch.current && *name == branch.name);
            BranchView {
                elsewhere: open.map(|(_, place)| place.clone()),
                branch,
            }
        });
        Ok(views.collect())
    }
}

/// One of the folders that Git knows, by the id of its place.
pub(super) struct Found {
    pub main: bool,
    pub place: PathBuf,
    /// Another one of them that is inside this one.
    pub holds: Option<PathBuf>,
    pub one: Checkout,
}

pub(super) async fn find_tree(git: &Git, tree: &str) -> Result<Found> {
    let all = git.checkouts().await?;
    let places = all.iter().map(|one| real(Path::new(&one.path)));
    let places: Vec<PathBuf> = places.collect();
    let is_meant = |place: &PathBuf| new_entry(place).id == tree;
    let at = places.iter().position(is_meant);
    let at = at.ok_or_else(|| EngineError::new("tree_unknown", tree))?;
    let place = places[at].clone();
    let mut others = places.iter().filter(|other| **other != place);
    let holds = others.find(|other| other.starts_with(&place) && other.is_dir());
    Ok(Found {
        main: at == 0,
        holds: holds.cloned(),
        one: all[at].clone(),
        place,
    })
}

async fn look_at(mut view: TreeView) -> TreeView {
    if view.missing || view.bare {
        return view;
    }
    let git = Git::new(&view.path);
    // One folder that cannot be read does not hide the others.
    if let Ok((status, operation)) = tokio::try_join!(git.status(), git.operation()) {
        view.changed = Some(status.changed_files());
        view.operation = operation.map(|running| running.kind);
    }
    view
}
