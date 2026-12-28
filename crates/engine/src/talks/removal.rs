//! Deletes conversations for good, if the user asked for exactly these. The
//! only place that changes something in the folders of the agents. What may go
//! and what has to stay is decided in ADR-0034.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use owo_git_domain::board::{Agent, Source, Talk};
use serde::Serialize;

use aside::{Failure, System, delete_all};
use attached::{attach, attached};

use super::opened::Opened;
use super::{Entry, Library, Places, blocking, entry};
use super::{Known, Place, belongs};
use crate::error::Result;
use crate::true_path::true_path;

mod aside;
mod attached;

pub(super) use aside::restored;

/// A conversation that was active this recently, in seconds, may go on.
pub const STILL_GOING: u64 = 3_600;
/// Why a conversation cannot be deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// It is open somewhere, or was a moment ago.
    Running,
    /// It is not in the trash any more.
    Wanted,
    /// It is not what the user saw.
    Changed,
    /// Another project has a file of the same conversation.
    Elsewhere,
    /// The system did not allow it, or it is no ordinary file.
    Failed,
    /// Some of its files were deleted, and the others could not be.
    Partly,
    /// Somebody else has deleted it already.
    Gone,
}

/// Why a conversation still on the board cannot go to the trash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protection {
    Open,
    Recent,
    Unknown,
    Archived,
    Task,
}

/// What deleting a conversation does. All of its files go, or none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Removal {
    pub talk: String,
    /// Of everything that goes.
    pub bytes: u64,
    /// How many files the conversation has.
    pub pieces: usize,
    pub refused: Option<Refusal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protection: Option<Protection>,
    /// Attached files stay, because another conversation uses them.
    pub files_stay: bool,
    /// These began with a copy of its last messages. Nobody can read what came
    /// before that any more.
    pub beginning_of: Vec<Source>,
    #[serde(skip)]
    agent: Option<Agent>,
    /// The ids of its files.
    #[serde(skip)]
    ids: Vec<String>,
    #[serde(skip)]
    files: Vec<Entry>,
    #[serde(skip)]
    folders: Vec<PathBuf>,
}

impl Removal {
    fn with(mut self, ids: Vec<String>) -> Self {
        self.ids = ids;
        self
    }

    /// The ids of its files, the newest last.
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Nothing of it is left, whoever deleted it.
    pub fn is_gone(&self) -> bool {
        matches!(self.refused, None | Some(Refusal::Gone))
    }

    pub fn refused(talk: &str, why: Refusal) -> Self {
        Removal {
            talk: talk.to_owned(),
            bytes: 0,
            pieces: 0,
            refused: Some(why),
            protection: None,
            files_stay: false,
            beginning_of: Vec::new(),
            agent: None,
            ids: Vec::new(),
            files: Vec::new(),
            folders: Vec::new(),
        }
    }
}

impl Library {
    /// The size of a conversation that was found before, without what is
    /// attached to it.
    pub fn bytes(&self, agent: Agent, talk: &str) -> u64 {
        let files = self.files_of(agent, talk);
        files.iter().map(|known| known.entry.size).sum()
    }

    /// Whether somebody may be at work in a conversation that was found before.
    pub async fn protection(&self, talk: &Talk) -> Result<Option<Protection>> {
        let ids: Vec<String> = talk.files().cloned().collect();
        let files = ids.iter().flat_map(|id| self.files_of(talk.agent, id));
        let files: Vec<Entry> = files.map(|known| known.entry).collect();
        let Some(root) = self.places.of(talk.agent) else {
            return Ok(Some(Protection::Unknown));
        };
        blocking(move || protection(&root, &files, &ids, SystemTime::now())).await
    }

    /// What deleting these conversations of a project would do. Changes nothing.
    /// Each has the ids of its files, the newest last. `wanted` are the folders of
    /// the project, and `others` the projects around it.
    pub async fn plan_removal(
        &self,
        talks: Vec<(Agent, Vec<String>)>,
        wanted: &[Place],
        others: &[PathBuf],
    ) -> Result<Vec<Removal>> {
        let plan = talks.into_iter().map(|(agent, ids)| {
            let files = ids.iter().map(|id| self.files_of(agent, id));
            let is_whole = files.clone().all(|files| !files.is_empty());
            let files: Vec<Known> = files.flatten().collect();
            // Files are found by the id alone, and one that was moved can lie in
            // two projects. The user only sees this one.
            let is_own = |known: &Known| known.whole && belongs(&known.folder, wanted, others);
            let refused = match files.iter().all(is_own) {
                false => Some(Refusal::Elsewhere),
                // One of them is gone, so this is not what the user saw.
                true => (!is_whole).then_some(Refusal::Changed),
            };
            let talk = ids.last().map(String::as_str).unwrap_or_default();
            Removal {
                agent: Some(agent),
                refused,
                pieces: ids.len(),
                files: files.into_iter().map(|known| known.entry).collect(),
                ..Removal::refused(talk, Refusal::Failed)
            }
            .with(ids)
        });
        let mut plan: Vec<Removal> = plan.collect();
        let places = self.places.clone();
        // Copies can lie in the folder of another work tree.
        let mut nearby: Vec<PathBuf> = self
            .lock()
            .values()
            .filter(|known| known.entry.agent == Agent::Claude)
            .filter_map(|known| known.entry.path.parent().map(Path::to_path_buf))
            .collect();
        nearby.sort();
        nearby.dedup();
        blocking(move || {
            let now = SystemTime::now();
            for removal in plan.iter_mut().filter(|one| one.refused.is_none()) {
                removal.refused = check(&places, removal, now);
            }
            attach(&mut plan, &nearby);
            plan
        })
        .await
    }

    /// Does what the plan says, if nothing changed since.
    pub async fn remove(&self, removal: &mut Removal) -> Result<()> {
        let mut plan = removal.clone();
        plan = blocking(move || {
            delete(&mut plan);
            plan
        })
        .await?;
        *removal = plan;
        tracing::info!(
            talk = removal.talk,
            bytes = removal.bytes,
            refused = ?removal.refused,
            "conversation deleted"
        );
        for file in &removal.files {
            self.lock().remove(&file.path);
            self.read.forget(&file.path);
            self.logs.forget(&file.path);
        }
        Ok(())
    }

    fn files_of(&self, agent: Agent, talk: &str) -> Vec<Known> {
        let known = self.lock();
        let fits = known.values().filter(|known| {
            known.entry.agent == agent && known.talk.as_ref().is_some_and(|own| own.id == talk)
        });
        fits.cloned().collect()
    }
}

fn check(places: &Places, removal: &Removal, now: SystemTime) -> Option<Refusal> {
    let root = places.of(removal.agent?);
    let Some(root) = &root.filter(|_| !removal.files.is_empty()) else {
        return Some(Refusal::Failed);
    };
    if !removal.files.iter().all(|file| is_inside(root, &file.path)) {
        return Some(Refusal::Failed);
    }
    protection(root, &removal.files, &removal.ids, now).map(|_| Refusal::Running)
}

/// Whether one of the files is open, or was written a moment ago.
fn protection(root: &Path, files: &[Entry], ids: &[String], now: SystemTime) -> Option<Protection> {
    let opened = Opened::read(root);
    if ids.iter().any(|id| opened.state(id).is_some()) {
        return Some(Protection::Open);
    }
    let limit = Duration::from_secs(STILL_GOING);
    let age = |file: &Entry| file.changed.and_then(|at| now.duration_since(at).ok());
    // A time in the future or none at all is no reason to delete.
    if files.iter().any(|file| age(file).is_none()) {
        return Some(Protection::Unknown);
    }
    files
        .iter()
        .filter_map(age)
        .any(|age| age < limit)
        .then_some(Protection::Recent)
}

/// An ordinary file in the folder of the agent, and no link to somewhere else.
fn is_inside(root: &Path, file: &Path) -> bool {
    let is_file = std::fs::symlink_metadata(file).is_ok_and(|data| data.is_file());
    let real = (true_path(root), true_path(file));
    is_file && matches!(real, (Ok(root), Ok(file)) if file.starts_with(&root))
}

fn delete(removal: &mut Removal) {
    let Some(agent) = removal.agent else {
        removal.refused = Some(Refusal::Failed);
        return;
    };
    let is_missing = |file: &Entry| matches!(file.path.try_exists(), Ok(false));
    if removal.files.iter().all(is_missing) {
        removal.refused = Some(Refusal::Gone);
        return;
    }
    // Somebody may have gone on with it a moment ago.
    let is_same = |file: &Entry| entry(file.path.clone(), agent).as_ref() == Some(file);
    if !removal.files.iter().all(is_same) {
        removal.refused = Some(Refusal::Changed);
        return;
    }
    let files: Vec<&Path> = removal
        .files
        .iter()
        .map(|file| file.path.as_path())
        .collect();
    if let Err(failure) = delete_all(&files, &System::default()) {
        let (refused, error) = match failure {
            Failure::Kept(error) => (Refusal::Failed, error),
            Failure::Partly(error) => (Refusal::Partly, error),
        };
        tracing::warn!(talk = removal.talk, %error, "conversation not deleted");
        removal.refused = Some(refused);
        return;
    }
    for folder in &removal.folders {
        let parts = attached(folder).try_for_each(std::fs::remove_dir_all);
        // With something unknown in it, the folder stays.
        let _ = std::fs::remove_dir(folder).or_else(ignore_full);
        if let Err(error) = parts {
            tracing::warn!(talk = removal.talk, %error, "attached files not deleted");
            removal.files_stay = true;
        }
    }
}

fn ignore_full(error: io::Error) -> io::Result<()> {
    tracing::debug!(%error, "folder of a conversation stays");
    Ok(())
}
