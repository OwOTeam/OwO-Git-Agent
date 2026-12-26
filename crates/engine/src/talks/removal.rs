//! Deletes conversations for good, if the user asked for exactly these. The
//! only place that changes something in the folders of the agents. What may go
//! and what has to stay is decided in ADR-0034.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use owo_git_domain::board::{Agent, Talk};
use serde::Serialize;

use super::opened::Opened;
use super::{Entry, Library, Places, blocking, each_line, entry, open};
use super::{Known, Place, belongs};
use crate::error::Result;
use crate::true_path::true_path;

/// A conversation that was active this recently, in seconds, may go on.
pub const STILL_GOING: u64 = 3_600;
/// What Claude Code keeps in a folder next to a conversation, under the same
/// name. Anything else in there is not ours to judge.
const ATTACHED: &[&str] = &["subagents", "tool-results", "mcp-tasks"];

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
    /// Attached files stay, because another conversation uses them.
    pub files_stay: bool,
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

    pub fn refused(talk: &str, why: Refusal) -> Self {
        Removal {
            talk: talk.to_owned(),
            bytes: 0,
            pieces: 0,
            refused: Some(why),
            files_stay: false,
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
    pub async fn may_go_on(&self, talk: &Talk) -> Result<bool> {
        let ids: Vec<String> = talk.files().cloned().collect();
        let files = ids.iter().flat_map(|id| self.files_of(talk.agent, id));
        let files: Vec<Entry> = files.map(|known| known.entry).collect();
        let Some(root) = self.places.of(talk.agent) else {
            return Ok(true);
        };
        blocking(move || is_going(&root, &files, &ids, SystemTime::now())).await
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
    is_going(root, &removal.files, &removal.ids, now).then_some(Refusal::Running)
}

/// Whether one of the files is open, or was written a moment ago.
fn is_going(root: &Path, files: &[Entry], ids: &[String], now: SystemTime) -> bool {
    let limit = Duration::from_secs(STILL_GOING);
    let is_recent = |file: &Entry| {
        // A time in the future or none at all is no reason to delete.
        let age = file.changed.and_then(|at| now.duration_since(at).ok());
        age.is_none_or(|age| age < limit)
    };
    let opened = Opened::read(root);
    files.iter().any(is_recent) || ids.iter().any(|id| opened.state(id).is_some())
}

/// An ordinary file in the folder of the agent, and no link to somewhere else.
fn is_inside(root: &Path, file: &Path) -> bool {
    let is_file = std::fs::symlink_metadata(file).is_ok_and(|data| data.is_file());
    let real = (true_path(root), true_path(file));
    is_file && matches!(real, (Ok(root), Ok(file)) if file.starts_with(&root))
}

/// Adds the attached files, unless another conversation still points to them,
/// and counts what goes.
fn attach(plan: &mut [Removal], nearby: &[PathBuf]) {
    let going: Vec<PathBuf> = plan
        .iter()
        .filter(|removal| removal.refused.is_none())
        .flat_map(|removal| removal.files.iter().map(|file| file.path.clone()))
        .collect();
    let folders = |removal: &Removal| -> Vec<PathBuf> {
        let own = removal
            .files
            .iter()
            .map(|file| file.path.with_extension(""));
        own.filter(|folder| attached(folder).next().is_some())
            .collect()
    };
    let wanted: Vec<String> = plan
        .iter()
        .filter(|removal| removal.refused.is_none())
        .flat_map(folders)
        .map(|folder| name_of(&folder))
        .collect();
    let used = mentioned(&wanted, nearby, &going);
    for removal in plan.iter_mut() {
        removal.bytes = removal.files.iter().map(|file| file.size).sum();
        if removal.refused.is_some() {
            continue;
        }
        let (stay, go): (Vec<PathBuf>, Vec<PathBuf>) = folders(removal)
            .into_iter()
            .partition(|folder| used.contains(&name_of(folder)));
        removal.files_stay = !stay.is_empty();
        let sizes = go.iter().flat_map(|folder| attached(folder));
        removal.bytes += sizes.map(|folder| size_of(&folder)).sum::<u64>();
        removal.folders = go;
    }
}

/// The id of a conversation, from the folder of what is attached to it.
fn name_of(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The parts of the folder of a conversation that belong to it for sure.
fn attached(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let is_folder = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|data| data.is_dir());
    let exists = is_folder(folder);
    let parts = ATTACHED.iter().map(move |name| (exists, name));
    let parts = parts.filter_map(|(exists, name)| exists.then_some(name));
    let folder = folder.to_path_buf();
    parts
        .map(move |name| folder.join(name))
        .filter(move |path| is_folder(path))
}

fn size_of(folder: &Path) -> u64 {
    let items = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let size = |item: std::fs::DirEntry| match item.metadata() {
        // `metadata` of an entry does not follow links.
        Ok(data) if data.is_dir() => size_of(&item.path()),
        Ok(data) => data.len(),
        Err(_) => 0,
    };
    items.map(size).sum()
}

/// Which of `talks` other conversations point to with a path. A copy names the
/// results of tools in the folder of the conversation it was made from.
fn mentioned(talks: &[String], nearby: &[PathBuf], going: &[PathBuf]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if talks.is_empty() {
        return found;
    }
    let mut files = Vec::new();
    for folder in nearby {
        // Conversations, and those of their helpers in `<id>/subagents`.
        collect(folder, 3, &mut files);
    }
    let is_going = |file: &Path| {
        going
            .iter()
            .any(|own| file == own || file.starts_with(own.with_extension("")))
    };
    let paths: Vec<(&String, [String; 2])> = talks
        .iter()
        .map(|talk| (talk, [format!("{talk}/"), format!("{talk}\\")]))
        .collect();
    for file in files.iter().filter(|file| !is_going(file)) {
        let read = open(file).and_then(|file| {
            each_line(file, |line| {
                for (talk, paths) in &paths {
                    let is_new = !found.contains(talk);
                    if is_new && paths.iter().any(|path| line.contains(path)) {
                        found.push((*talk).clone());
                    }
                }
                found.len() < talks.len()
            })
        });
        // What cannot be read could need all of them.
        if read.is_err() {
            return talks.to_vec();
        }
    }
    found
}

fn collect(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let items = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for item in items {
        let path = item.path();
        let Ok(kind) = item.file_type() else { continue };
        if kind.is_dir() && depth > 1 {
            collect(&path, depth - 1, found);
        } else if path.extension().is_some_and(|ending| ending == "jsonl") {
            found.push(path);
        }
    }
}

fn delete(removal: &mut Removal) {
    let Some(agent) = removal.agent else {
        removal.refused = Some(Refusal::Failed);
        return;
    };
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
    if let Err(error) = delete_all(&files) {
        tracing::warn!(talk = removal.talk, %error, "conversation not deleted");
        removal.refused = Some(Refusal::Failed);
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

/// All of them or none. What cannot be renamed cannot be deleted either, for
/// example because a program on Windows has it open, and a name can be given
/// back.
fn delete_all(files: &[&Path]) -> io::Result<()> {
    if let [file] = files {
        return std::fs::remove_file(file);
    }
    let aside = |file: &Path| file.with_extension("jsonl.deleted");
    let mut moved: Vec<&Path> = Vec::new();
    for file in files {
        if let Err(error) = std::fs::rename(file, aside(file)) {
            for file in moved {
                std::fs::rename(aside(file), file)?;
            }
            return Err(error);
        }
        moved.push(file);
    }
    files
        .iter()
        .try_for_each(|file| std::fs::remove_file(aside(file)))
}

fn ignore_full(error: io::Error) -> io::Result<()> {
    tracing::debug!(%error, "folder of a conversation stays");
    Ok(())
}
