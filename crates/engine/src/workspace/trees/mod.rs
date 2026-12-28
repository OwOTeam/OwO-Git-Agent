//! Several folders of one repository, each with a branch of its own. They
//! belong to a project of the list and can be opened like one, with its
//! settings, but they are no projects themselves (DESIGN 5.65).

mod change;
mod view;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use owo_git_domain::model::RepoEntry;
use serde::Serialize;

pub use change::{Farewell, NewTree, Oblivion};
pub use view::{BranchView, Elsewhere, TreeSize, TreeView};

use super::{Workspace, lock};
use crate::error::Result;
use crate::git::{Git, branch_in, further_folders, shared_storage};
use crate::store::new_entry;
use crate::true_path::real;

/// A folder that exists, for the list of projects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenTree {
    /// The project it belongs to.
    pub parent: String,
    /// With the settings of that project, and an id that works like one.
    pub project: RepoEntry,
    /// `None` if there is a commit instead of a branch.
    pub branch: Option<String>,
    /// A task of an agent works there.
    pub task: bool,
}

/// How much it may cost to look at a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    /// Git is asked. It also knows further folders that are gone, and which
    /// commits there are.
    Whole,
    /// For what is asked every few seconds, all day long: reads files and starts
    /// no program.
    Brief,
}

/// Why a folder is left to a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskMark {
    /// `None` if the notes about the task cannot be read.
    pub title: Option<String>,
}

impl Workspace {
    /// The further folders of all projects. Only reads a few small files.
    pub fn all_trees(&self) -> Vec<OpenTree> {
        let repos = self.parents();
        let mut trees: Vec<OpenTree> = Vec::new();
        for repo in &repos {
            for folder in folders_beside(repo) {
                let project = entry_for(&folder, repo);
                let known = repos.iter().any(|repo| repo.id == project.id)
                    || trees.iter().any(|tree| tree.project.id == project.id);
                if known {
                    continue;
                }
                trees.push(OpenTree {
                    parent: repo.id.clone(),
                    branch: branch_in(&folder),
                    task: self.task_in(&folder).is_some(),
                    project,
                });
            }
        }
        trees
    }

    /// The project that this folder belongs to. Conversations, the board and
    /// what is known about secrets are kept for the project.
    pub(super) fn project(&self, id: &str) -> Result<RepoEntry> {
        let known = lock(&self.registry).get(id);
        known.or_else(|unknown| self.tree_of(id).map(|(_, parent)| parent).ok_or(unknown))
    }

    /// The same for what is kept even if the project is unknown. The board also
    /// begins with it, because it reads and writes the files of the project.
    pub(super) fn project_id(&self, id: &str) -> String {
        self.project(id)
            .map_or_else(|_| id.to_owned(), |project| project.id)
    }

    /// A further folder by its id, and the project it belongs to.
    pub(super) fn tree_of(&self, id: &str) -> Option<(RepoEntry, RepoEntry)> {
        self.parents().into_iter().find_map(|repo| {
            let folders = folders_beside(&repo).into_iter();
            let mut entries = folders.map(|folder| entry_for(&folder, &repo));
            let entry = entries.find(|entry| entry.id == id)?;
            Some((entry, repo))
        })
    }

    /// Recheck ownership without the cache used for displaying hook activity.
    /// A listed project owns its own folder, even if it is also a work tree.
    pub(super) fn project_roots(&self) -> Vec<(PathBuf, String)> {
        let repos = self.parents();
        let own = repos
            .iter()
            .map(|repo| (real(Path::new(&repo.path)), repo.id.clone()));
        let mut found: BTreeMap<PathBuf, String> = own.collect();
        for repo in repos {
            // A listed checkout also owns the unlisted main folder.
            let trees = folders_beside(&repo).into_iter().chain(main_folder(&repo));
            for tree in trees {
                found.entry(real(&tree)).or_insert_with(|| repo.id.clone());
            }
        }
        found.into_iter().collect()
    }

    pub(super) fn other_roots(&self, id: &str) -> Vec<PathBuf> {
        self.project_roots()
            .into_iter()
            .filter_map(|(root, owner)| (owner != id).then_some(root))
            .collect()
    }

    /// All folders of a project, its own among them.
    pub(super) async fn folders_of(&self, id: &str, look: Look) -> Result<Vec<PathBuf>> {
        let repo = self.project(id)?;
        let own = PathBuf::from(&repo.path);
        let mut folders = match look {
            Look::Whole => Git::new(&own).worktrees().await?,
            Look::Brief => {
                let mut folders = folders_beside(&repo);
                folders.extend(main_folder(&repo));
                // As Git would name it, if the project is named by a link.
                folders.push(real(&own));
                folders
            }
        };
        folders.push(own);
        Ok(folders)
    }

    /// Settings of a further folder are those of its project.
    pub(super) fn update_parent(&self, entry: RepoEntry) -> Result<RepoEntry> {
        let parent = self.project(&entry.id)?;
        let (folder, wanted) = (PathBuf::from(&entry.path), parent.clone());
        let updated = self.update_listed(RepoEntry {
            id: wanted.id,
            path: wanted.path,
            name: wanted.name,
            group: wanted.group,
            pinned: wanted.pinned,
            ..entry
        })?;
        Ok(entry_for(&folder, &updated))
    }

    /// Folders in which a repository was made come first, so that the others
    /// belong to them.
    fn parents(&self) -> Vec<RepoEntry> {
        let mut repos = self.repos();
        repos.sort_by_key(|repo| !Path::new(&repo.path).join(".git").is_dir());
        repos
    }
}

/// Where the repository of a project was made, unless it is only a part of
/// another one.
fn main_folder(repo: &RepoEntry) -> Option<PathBuf> {
    let shared = shared_storage(Path::new(&repo.path))?;
    let is_usual = shared.ends_with(".git");
    let folder = shared.parent().filter(|_| is_usual)?;
    Some(folder.to_path_buf())
}

fn folders_beside(repo: &RepoEntry) -> Vec<PathBuf> {
    let place = Path::new(&repo.path);
    let Some(shared) = shared_storage(place) else {
        return Vec::new();
    };
    let folders = further_folders(&shared).into_iter();
    folders.filter(|folder| folder != place).collect()
}

/// The folder with the settings of its project.
fn entry_for(folder: &Path, parent: &RepoEntry) -> RepoEntry {
    let RepoEntry { id, path, name, .. } = new_entry(folder);
    RepoEntry {
        id,
        path,
        name,
        pinned: false,
        ..parent.clone()
    }
}

/// A nested project has its own consent, even inside another work tree.
pub(super) fn innermost<'a>(
    roots: &'a [(PathBuf, String)],
    folder: &Path,
) -> Option<&'a (PathBuf, String)> {
    roots
        .iter()
        .filter(|(root, _)| folder.starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
}
