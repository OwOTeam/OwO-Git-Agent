//! What the user has agreed to about the hooks of agents outside: in which
//! projects, and in which files such a hook was written.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use owo_git_domain::model::RepoEntry;
use serde::{Deserialize, Serialize};

use super::lock;
use crate::error::Result;
use crate::store::{Home, read_json, write_json};

pub(super) struct Consents {
    file: PathBuf,
    rules: Mutex<Rules>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rules {
    /// Ids of the projects. Nothing happens until the user wants it.
    projects: BTreeSet<String>,
    /// Files that a hook was written to. The variables that move the settings
    /// of an agent can be other ones when it is taken out again.
    hooks: BTreeSet<PathBuf>,
}

impl Consents {
    pub fn open(home: &Home, name: &str) -> Result<Self> {
        let file = home.config.join(name);
        Ok(Consents {
            rules: Mutex::new(read_json(&file)?.unwrap_or_default()),
            file,
        })
    }

    /// Saved first: a consent that was taken back must not come again.
    fn change(&self, change: impl FnOnce(&mut Rules)) -> Result<()> {
        let mut rules = lock(&self.rules);
        let mut new = rules.clone();
        change(&mut new);
        write_json(&self.file, &new)?;
        *rules = new;
        Ok(())
    }

    pub fn has(&self, project: &str) -> bool {
        lock(&self.rules).projects.contains(project)
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.rules).projects.is_empty()
    }

    pub fn set(&self, project: &str, on: bool) -> Result<()> {
        if self.has(project) == on {
            return Ok(());
        }
        self.change(|rules| {
            match on {
                true => rules.projects.insert(project.to_owned()),
                false => rules.projects.remove(project),
            };
        })
    }

    /// Nobody can see or take back a consent for something that is no project.
    pub fn keep_only(&self, repos: &[RepoEntry]) -> Result<()> {
        let is_known = |id: &String| repos.iter().any(|repo| repo.id == *id);
        if lock(&self.rules).projects.iter().all(is_known) {
            return Ok(());
        }
        self.change(|rules| rules.projects.retain(is_known))
    }

    pub fn hooked(&self) -> BTreeSet<PathBuf> {
        lock(&self.rules).hooks.clone()
    }

    pub fn note_hook(&self, file: &Path, is_there: bool) -> Result<()> {
        if lock(&self.rules).hooks.contains(file) == is_there {
            return Ok(());
        }
        self.change(|rules| {
            match is_there {
                true => rules.hooks.insert(file.to_path_buf()),
                false => rules.hooks.remove(file),
            };
        })
    }
}
