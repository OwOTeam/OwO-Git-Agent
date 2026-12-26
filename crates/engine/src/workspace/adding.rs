//! The ways onto the list of projects. The real folder of the repository
//! decides whether it is there already, however it was named.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use owo_git_domain::model::RepoEntry;
use serde::Serialize;

use super::places::around;
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::git::{Around, Git};
use crate::store::{new_entry, scan_for_repositories};
use crate::true_path::real;

/// How far below a folder repositories are looked for.
const DEPTH: usize = 4;

/// Projects of the list and their further folders, by the place where they are.
type Listed = HashMap<PathBuf, RepoEntry>;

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
        let added = self.add_or_find(path, &self.listed()).await;
        added.map(|(entry, _)| entry)
    }

    /// Also says whether it was `listed` before.
    async fn add_or_find(&self, path: &Path, listed: &Listed) -> Result<(RepoEntry, bool)> {
        if !path.is_dir() {
            let path = path.display().to_string();
            return Err(EngineError::new("folder_missing", path));
        }
        let root = real(&Git::new(path).root().await?);
        if let Some(known) = listed.get(&root) {
            return Ok((known.clone(), true));
        }
        let mut entry = new_entry(&root);
        // It came with its project a moment ago, as a further folder of it.
        if let Ok(new) = self.repo(&entry.id) {
            return Ok((new, false));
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
        // What one of them brings along is as new as itself.
        let listed = self.listed();
        let mut results = Vec::new();
        for path in paths {
            let added = self.add_or_find(Path::new(path), &listed).await;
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
            let place = real(&folder);
            if let Ok(Around::Repository(root)) = around(&place, &place).await {
                found.push(root);
            }
        }
        Ok(self.candidates(found))
    }

    /// Marks what is on the list. The same folder under two names counts once.
    pub fn candidates(&self, paths: Vec<PathBuf>) -> Vec<Candidate> {
        let listed = self.listed();
        let mut seen = HashSet::new();
        let mut candidates = Vec::new();
        for path in paths {
            let folder = real(&path);
            let added = listed.contains_key(&folder);
            if seen.insert(folder) {
                let path = path.display().to_string();
                candidates.push(Candidate { path, added });
            }
        }
        candidates
    }

    /// A path there can be older than a move that left a link behind, so it is
    /// not compared as it is written. It is not changed either.
    fn listed(&self) -> Listed {
        let trees = self.all_trees().into_iter().map(|tree| tree.project);
        let all = trees.chain(self.repos());
        all.map(|repo| (real(Path::new(&repo.path)), repo))
            .collect()
    }
}
