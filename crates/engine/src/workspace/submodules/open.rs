//! A submodule that the user has opened: a project of its own on the list, below
//! the one it belongs to (DESIGN 5.68, ADR-0039).

use std::path::{Path, PathBuf};

use owo_git_domain::model::RepoEntry;
use serde::Serialize;

use super::view::look_at;
use crate::error::{EngineError, Result};
use crate::git::{Home, own_storage};
use crate::true_path::true_path;
use crate::workspace::{Workspace, lock};

/// A project of the list that is a submodule of another one there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub project: String,
    /// The innermost project around it.
    pub parent: String,
}

impl Workspace {
    /// Puts the submodule on the list. What the user has allowed for the project
    /// around it does not count: it is often the work of somebody else.
    pub async fn open_submodule(&self, id: &str, path: &str) -> Result<RepoEntry> {
        let git = self.git(id)?;
        let folder = git.path().join(path);
        // Without its own repository, Git would find the project around it.
        if look_at(&git, path).await?.home != Home::Open {
            let folder = folder.display().to_string();
            return Err(EngineError::new("folder_missing", folder));
        }
        self.add(&folder).await
    }

    /// Which projects belong to which. Only reads a few small files.
    pub fn parts(&self) -> Vec<Part> {
        let around = self.folders_with_parts();
        let parts = self.repos().into_iter().filter_map(|repo| {
            let parent = holder(&around, Path::new(&repo.path))?;
            Some(Part {
                project: repo.id,
                parent,
            })
        });
        parts.collect()
    }

    /// The project around a submodule, if it is on the list.
    pub(in crate::workspace) fn project_around(&self, folder: &Path) -> Option<RepoEntry> {
        let parent = holder(&self.folders_with_parts(), folder)?;
        self.repo(&parent).ok()
    }

    /// A project of the list that is at this place or inside of it.
    pub(in crate::workspace) fn listed_in(&self, folder: &Path) -> Option<RepoEntry> {
        let repos = lock(&self.registry).all().to_vec();
        repos
            .into_iter()
            .find(|repo| Path::new(&repo.path).starts_with(folder))
    }

    /// All folders of all projects, and which project each belongs to.
    fn folders_with_parts(&self) -> Vec<(PathBuf, String)> {
        let main = self.repos().into_iter();
        let main = main.map(|repo| (repo.path.into(), repo.id));
        let further = self.all_trees().into_iter();
        let further = further.map(|tree| (tree.project.path.into(), tree.parent));
        main.chain(further).collect()
    }
}

/// Git keeps the history of a submodule in the storage of the folder around it.
/// Another repository that just lies in there has its own.
fn holder(around: &[(PathBuf, String)], folder: &Path) -> Option<String> {
    let inside = |place: &PathBuf| place != folder && folder.starts_with(place);
    let mut around: Vec<_> = around.iter().filter(|(place, _)| inside(place)).collect();
    if around.is_empty() {
        return None;
    }
    let own = true_path(own_storage(folder)?).ok()?;
    around.sort_by_key(|(place, _)| std::cmp::Reverse(place.components().count()));
    let found = around.into_iter().find(|(place, _)| {
        let storage = own_storage(place).and_then(|storage| true_path(storage).ok());
        storage.is_some_and(|storage| own.starts_with(storage.join("modules")))
    });
    found.map(|(_, project)| project.clone())
}
