//! The old reader knows only two grants. Keep the more restrictive settings
//! in the full file until the legacy file has been replaced.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Reads, Requests, Workspace, lock};
use crate::error::{EngineError, Result};
use crate::store::{Home, Registry, read_json, write_json, write_second};

const OLD: &str = "settings.sharing.json";
const FILE: &str = "settings.asking.json";

// Least permissive first. Each cannot offer a lasting grant.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharingLevel {
    Each,
    #[default]
    First,
    Read,
    Ask,
}

impl SharingLevel {
    pub(super) fn reads(self) -> bool {
        matches!(self, Self::Read | Self::Ask)
    }
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Old {
    all: bool,
    projects: BTreeSet<String>,
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Levels {
    pub all: SharingLevel,
    pub projects: BTreeMap<String, SharingLevel>,
    // Distinguish a missing legacy grant from a project added after this save.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    inherited: BTreeSet<String>,
}

#[derive(Serialize)]
pub struct SharingView {
    pub all: SharingLevel,
    pub projects: BTreeMap<String, SharingLevel>,
    pub active: BTreeSet<String>,
}

impl Levels {
    pub fn level(&self, id: &str) -> SharingLevel {
        self.projects.get(id).copied().unwrap_or(self.all)
    }

    fn old(&self) -> Old {
        // Old versions have no way to exclude one project from a global grant.
        let all = self.all.reads() && self.projects.values().all(|level| level.reads());
        let projects = self
            .projects
            .iter()
            .filter(|(_, level)| level.reads())
            .map(|(id, _)| id.clone())
            .chain(self.inherited.iter().cloned())
            .collect();
        Old { all, projects }
    }

    fn open(home: &Home) -> Result<Self> {
        let old: Old = read_json(&home.config.join(OLD))?.unwrap_or_default();
        let Some(mut saved) = read_json::<Self>(&home.config.join(FILE))? else {
            let projects = old
                .projects
                .into_iter()
                .map(|id| (id, SharingLevel::Read))
                .collect();
            let all = if old.all {
                SharingLevel::Read
            } else {
                SharingLevel::First
            };
            return Ok(Self {
                all,
                projects,
                ..Self::default()
            });
        };
        // A crash between renames or a revocation made by an older version.
        let expected = saved.old();
        if expected.all && !old.all {
            saved.all = SharingLevel::First;
        }
        if !old.all {
            for id in saved.inherited.difference(&old.projects) {
                saved.projects.insert(id.clone(), SharingLevel::First);
            }
        }
        for (id, level) in &mut saved.projects {
            if level.reads() && !old.projects.contains(id) && !old.all {
                *level = SharingLevel::First;
            }
        }
        Ok(saved)
    }

    fn save(
        &mut self,
        workspace: &Workspace,
        project: Option<&str>,
        level: Option<SharingLevel>,
    ) -> Result<()> {
        let mut next = self.clone();
        match (project, level) {
            (_, Some(SharingLevel::Read)) | (None, None) => {
                return Err(EngineError::code("bad_request"));
            }
            (None, Some(level)) => next.all = level,
            (Some(id), Some(level)) => {
                next.projects.insert(id.to_owned(), level);
            }
            (Some(id), None) => {
                next.projects.remove(id);
            }
        }
        let folder = &workspace.home.config;
        next.inherited.clear();
        if next.all.reads() && !next.old().all {
            for repo in lock(&workspace.registry).all() {
                if !next.projects.contains_key(&repo.id) {
                    next.inherited.insert(repo.id.clone());
                }
            }
        }
        // Each change affects either one exception or the default. Record a
        // downgrade first: the old file alone cannot distinguish a withdrawn
        // global grant from one that has an exception.
        let at = |levels: &Self| project.map_or(levels.all, |id| levels.level(id));
        let strict = if at(&next) <= at(self) { &next } else { &*self };
        let file = folder.join(FILE);
        let saved = read_json::<Self>(&file)?;
        // Even a default snapshot matters: if missing, a legacy grant would
        // migrate back as Read after an interrupted write.
        if saved.as_ref() != Some(strict) && (saved.is_some() || next != *self) {
            write_json(&file, strict)?;
        }
        write_second(&folder.join(OLD), &next.old())?;
        if strict != &next {
            write_json(&file, &next)?;
        }
        *self = next;
        Ok(())
    }
}

impl Requests {
    pub(in crate::workspace) fn new(home: &Home, registry: &Registry) -> Result<Self> {
        let requests = Self::default();
        let mut saved = Levels::open(home)?;
        saved.projects.retain(|id, _| registry.get(id).is_ok());
        lock(&requests.reads).sharing.saved = saved;
        Ok(requests)
    }
}

impl Reads {
    pub(super) fn save_levels(
        &mut self,
        workspace: &Workspace,
        project: Option<&str>,
        level: Option<SharingLevel>,
    ) -> Result<()> {
        let result = self.sharing.saved.save(workspace, project, level);
        if let Err(error) = &result
            && error.code != "bad_request"
        {
            // Either file may already have changed. Revoke live access even
            // when the damaged file also prevents reloading the settings.
            self.sharing.saved = Levels::open(&workspace.home).unwrap_or_else(|_| Levels {
                all: SharingLevel::Each,
                ..Levels::default()
            });
            self.stop_sharing(|_| true, super::sharing::DENIED);
            workspace.requests.changed_reads();
        }
        result
    }
}
