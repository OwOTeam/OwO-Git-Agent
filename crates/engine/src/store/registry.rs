//! The list of projects.

use std::path::{Path, PathBuf};

use owo_git_domain::diff::fingerprint;
use owo_git_domain::model::{AgentPolicy, AiPolicy, LogoChoice, RepoEntry};
use serde::{Deserialize, Serialize};

use super::files::{read_json, write_json};
use super::more::{read_more_of_projects, split_projects};
use crate::error::{EngineError, Result};

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Content {
    repos: Vec<RepoEntry>,
}

pub struct Registry {
    file: PathBuf,
    repos: Vec<RepoEntry>,
}

impl Registry {
    pub fn load(file: PathBuf) -> Result<Self> {
        let content: Content = read_json(&file)?.unwrap_or_default();
        let mut repos = content.repos;
        read_more_of_projects(&file, &mut repos)?;
        Ok(Registry { file, repos })
    }

    pub fn all(&self) -> &[RepoEntry] {
        &self.repos
    }

    pub fn get(&self, id: &str) -> Result<RepoEntry> {
        let found = self.repos.iter().find(|repo| repo.id == id);
        found
            .cloned()
            .ok_or_else(|| EngineError::new("unknown_project", id))
    }

    /// Adding a project twice keeps the first entry.
    pub fn add(&mut self, entry: RepoEntry) -> Result<RepoEntry> {
        if let Some(known) = self.repos.iter().find(|repo| repo.id == entry.id) {
            return Ok(known.clone());
        }
        self.change(|repos| repos.push(entry.clone()))?;
        Ok(entry)
    }

    pub fn update(&mut self, entry: RepoEntry) -> Result<RepoEntry> {
        self.get(&entry.id)?;
        self.change(|repos| {
            for repo in repos.iter_mut().filter(|repo| repo.id == entry.id) {
                *repo = entry.clone();
            }
        })?;
        Ok(entry)
    }

    /// Takes a project off the list. Its folder is never touched.
    pub fn remove(&mut self, id: &str) -> Result<RepoEntry> {
        let entry = self.get(id)?;
        self.change(|repos| repos.retain(|repo| repo.id != id))?;
        Ok(entry)
    }

    /// Saves first and only then changes the list in memory.
    fn change(&mut self, edit: impl FnOnce(&mut Vec<RepoEntry>)) -> Result<()> {
        let mut repos = self.repos.clone();
        edit(&mut repos);
        let first = split_projects(&self.file, &repos)?;
        write_json(&self.file, &Content { repos: first })?;
        self.repos = repos;
        Ok(())
    }
}

/// Describes a repository. The id comes from the path, so removing a project
/// and adding it again gives the same id.
pub fn new_entry(root: &Path) -> RepoEntry {
    let name = |path: Option<&Path>| {
        path.and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let path = root.to_string_lossy().into_owned();
    RepoEntry {
        id: fingerprint(path.as_bytes()),
        name: name(Some(root)),
        group: name(root.parent()),
        pinned: false,
        ai_policy: AiPolicy::Ask,
        agent_policy: AgentPolicy::Ask,
        logo: LogoChoice::Auto,
        wiki: None,
        chat_model: None,
        agent_models: owo_git_domain::agent_model::AgentModels::default(),
        check: None,
        skill_pack: None,
        path,
    }
}
