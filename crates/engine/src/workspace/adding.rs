//! The ways onto the list of projects. The real folder of the repository
//! decides whether it is there already, however it was named.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use owo_git_domain::model::RepoEntry;
use serde::Serialize;

use super::{Workspace, lock, without_prefix};
use crate::error::{EngineError, Result};
use crate::git::{Around, Git};
use crate::store::{new_entry, scan_for_repositories};

/// How far below a folder repositories are looked for.
const DEPTH: usize = 4;

/// Result for one folder when several are added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddResult {
    pub path: String,
    pub repo: Option<RepoEntry>,
    pub error: Option<&'static str>,
    /// It was on the list before. The entry is as it was.
    pub known: bool,
}

/// A repository that could be added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Candidate {
    pub path: String,
    /// On the list already, or a further folder of a project there.
    pub added: bool,
}

impl Workspace {
    /// Adds the repository that contains `path`.
    pub async fn add(&self, path: &Path) -> Result<RepoEntry> {
        self.add_or_find(path).await.map(|(entry, _)| entry)
    }

    /// Also says whether it was there before.
    async fn add_or_find(&self, path: &Path) -> Result<(RepoEntry, bool)> {
        if !path.is_dir() {
            let path = path.display().to_string();
            return Err(EngineError::new("folder_missing", path));
        }
        let root = real(&Git::new(path).root().await?);
        let mut entry = new_entry(&root);
        // A further folder of a project belongs to it already.
        if let Ok(known) = self.repo(&entry.id) {
            return Ok((known, true));
        }
        if let Some(around) = self.project_around(&root) {
            entry.group = around.group;
        }
        let added = lock(&self.registry).add(entry)?;
        self.look_back(&added.id, false);
        Ok((added, false))
    }

    /// One bad folder does not stop the others.
    pub async fn add_many(&self, paths: &[String]) -> Vec<AddResult> {
        let mut results = Vec::new();
        for path in paths {
            let added = self.add_or_find(Path::new(path)).await;
            results.push(AddResult {
                path: path.clone(),
                error: added.as_ref().err().map(|error| error.code),
                known: added.as_ref().is_ok_and(|(_, known)| *known),
                repo: added.ok().map(|(entry, _)| entry),
            });
        }
        results
    }

    /// The repositories below a folder. Without any, the one it is a part of.
    pub async fn find_in_folder(&self, folder: PathBuf) -> Result<Vec<Candidate>> {
        // Reading many folders would hold up other requests.
        let below = folder.clone();
        let mut found = tokio::task::spawn_blocking(move || scan_for_repositories(&below, DEPTH))
            .await
            .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
        if found.is_empty() {
            found.extend(repository_around(&real(&folder)).await);
        }
        Ok(self.candidates(found))
    }

    /// Marks what is on the list. The same folder under two names counts once.
    pub fn candidates(&self, paths: Vec<PathBuf>) -> Vec<Candidate> {
        let trees = self.all_trees().into_iter().map(|tree| tree.project);
        let listed: HashSet<PathBuf> = self
            .repos()
            .into_iter()
            .chain(trees)
            .map(|repo| repo.path.into())
            .collect();
        let mut seen = HashSet::new();
        let mut candidates = Vec::new();
        for path in paths {
            let folder = real(&path);
            let added = listed.contains(&folder);
            if seen.insert(folder) {
                let path = path.display().to_string();
                candidates.push(Candidate { path, added });
            }
        }
        candidates
    }
}

/// Without links and other detours. A folder that is gone stays as it is named.
fn real(folder: &Path) -> PathBuf {
    folder
        .canonicalize()
        .map_or_else(|_| folder.to_owned(), without_prefix)
}

/// Not if it leaves the folder out: many keep their settings in a repository
/// around everything else.
async fn repository_around(folder: &Path) -> Option<PathBuf> {
    let Ok(Around::Repository(root)) = Git::new(folder).surroundings().await else {
        return None;
    };
    let root = real(&root);
    let left_out = Git::new(&root).leaves_out(folder).await.unwrap_or(true);
    (!left_out).then_some(root)
}
