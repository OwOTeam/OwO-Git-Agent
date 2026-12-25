//! Reads the conversations that coding agents keep on this computer.
//!
//! Nothing is ever written there. [`removal`] deletes conversations if the user
//! asks for it, and is the only part that changes something. The files of a project can have hundreds of
//! megabytes, nearly all of it output of tools, so the readers skip what the
//! board does not need and remember every file until it changes.

mod claude;
mod codex;
mod lines;
mod log;
mod opened;
mod removal;
mod tasks;
mod transcript;
mod words;

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use owo_git_domain::board::mention::mention;
use owo_git_domain::board::transcript::Said;
use owo_git_domain::board::{Agent, Talk};
use ruzstd::decoding::StreamingDecoder;
use serde::Serialize;

use crate::error::{EngineError, Result};
use crate::store::Home;

pub use log::Found;
pub use removal::{Refusal, Removal, STILL_GOING};

/// Files that are read at the same time.
const PARALLEL_FILES: usize = 6;

/// Where the agents keep their data.
#[derive(Debug, Clone, Default)]
struct Places {
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
}

/// Where an agent keeps its settings and conversations.
pub(crate) fn folder_of(home: &Home, agent: Agent) -> Option<PathBuf> {
    let places = Places::locate(home);
    match agent {
        Agent::Claude => places.claude,
        Agent::Codex => places.codex,
    }
}

/// Where Claude Code keeps its MCP servers. Without the variable, the file is
/// beside its folder and not in it.
pub(crate) fn claude_settings(home: &Home) -> Option<PathBuf> {
    let folder = Places::locate(home).claude?;
    let is_moved = std::env::var_os("CLAUDE_CONFIG_DIR").is_some_and(|value| !value.is_empty());
    if home.isolated || is_moved {
        return Some(folder.join(".claude.json"));
    }
    Some(folder.parent()?.join(".claude.json"))
}

impl Places {
    fn locate(home: &Home) -> Self {
        if home.isolated {
            // A test must never see the real conversations.
            return Places {
                claude: Some(home.data.join("agents/claude")),
                codex: Some(home.data.join("agents/codex")),
            };
        }
        let user = directories::BaseDirs::new().map(|folders| folders.home_dir().to_path_buf());
        // Both agents let people move their folder with a variable.
        let place = |variable: &str, name: &str| {
            let moved = std::env::var_os(variable).filter(|value| !value.is_empty());
            moved
                .map(PathBuf::from)
                .or_else(|| user.as_ref().map(|user| user.join(name)))
        };
        Places {
            claude: place("CLAUDE_CONFIG_DIR", ".claude"),
            codex: place("CODEX_HOME", ".codex"),
        }
    }
}

/// The conversations of one agent on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    pub agent: Agent,
    pub folder: Option<String>,
    /// The folder exists, so the agent was used here.
    pub found: bool,
    pub talks: usize,
}

/// Where conversations about a project are held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub folder: PathBuf,
    /// Folders inside count as well.
    pub below: bool,
}

impl Place {
    fn holds(&self, folder: &Path) -> bool {
        if self.below {
            folder.starts_with(&self.folder)
        } else {
            folder == self.folder
        }
    }
}

/// Whether reading on is worth it. The folder is known after the first lines.
fn may_belong(folder: Option<&Path>, wanted: &[Place]) -> bool {
    folder.is_none_or(|folder| wanted.iter().any(|place| place.holds(folder)))
}

/// Whether a conversation in this folder is one of the project in `wanted`, and
/// not of one of the `others`. The innermost project wins.
fn belongs(folder: &Path, wanted: &[Place], others: &[PathBuf]) -> bool {
    let depth = |folder: &PathBuf| folder.components().count();
    let own = wanted.iter().filter(|place| place.holds(folder));
    let other = others.iter().filter(|other| folder.starts_with(other));
    let other = other.map(depth).max();
    // `None` is less than any number.
    own.map(|place| depth(&place.folder))
        .max()
        .is_some_and(|own| Some(own) >= other)
}

/// A file with the conversation it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    path: PathBuf,
    agent: Agent,
    size: u64,
    changed: Option<SystemTime>,
}

#[derive(Debug, Clone)]
struct Known {
    entry: Entry,
    /// Folder the conversation was started in.
    folder: PathBuf,
    /// Whether the file was read to its end. A conversation of another project
    /// is left after its first lines.
    whole: bool,
    /// `None` if nobody asked for anything.
    talk: Option<Arc<Talk>>,
}

/// All conversations, read once and again after a change.
pub struct Library {
    places: Places,
    known: Mutex<HashMap<PathBuf, Known>>,
    /// What the agents did, for the files somebody asked about.
    logs: log::Logs,
}

impl Library {
    pub fn new(home: &Home) -> Self {
        Library {
            places: Places::locate(home),
            known: Mutex::default(),
            logs: Mutex::default(),
        }
    }

    /// Conversations held in one of `wanted`. `others` are folders of projects
    /// of their own, which may lie inside.
    /// Only the agents in `allowed` are read at all.
    pub async fn talks(
        &self,
        wanted: &[Place],
        others: &[PathBuf],
        allowed: &[Agent],
    ) -> Result<Vec<Talk>> {
        let mut places = self.places.clone();
        if !allowed.contains(&Agent::Claude) {
            places.claude = None;
        }
        if !allowed.contains(&Agent::Codex) {
            places.codex = None;
        }
        let asked = wanted.to_vec();
        let entries = blocking(move || {
            let mut entries = Vec::new();
            if let Some(root) = &places.claude {
                entries.extend(claude::files(root, &asked));
            }
            if let Some(root) = &places.codex {
                entries.extend(codex::files(root));
            }
            entries
        })
        .await?;

        let mut talks = Vec::new();
        for group in entries.chunks(PARALLEL_FILES) {
            let mut tasks = Vec::new();
            for entry in group {
                match self.remembered(entry, wanted) {
                    Some(known) => talks.push(known),
                    None => {
                        let (entry, wanted) = (entry.clone(), wanted.to_vec());
                        tasks.push(tokio::task::spawn_blocking(move || read(entry, &wanted)));
                    }
                }
            }
            for task in tasks {
                let known = task
                    .await
                    .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
                // One damaged or vanished file does not stop the others.
                let Some(known) = known else { continue };
                self.lock().insert(known.entry.path.clone(), known.clone());
                talks.push(known);
            }
        }
        let belongs = |known: &Known| belongs(&known.folder, wanted, others);
        // The same order every time, whatever was remembered.
        talks.sort_by(|a, b| a.entry.path.cmp(&b.entry.path));
        Ok(talks
            .into_iter()
            .filter(belongs)
            .filter_map(|known| known.talk)
            .map(|talk| Talk::clone(&talk))
            .collect())
    }

    /// Where each agent keeps its conversations, and how many files there are.
    /// Nothing is read for this.
    pub async fn sources(&self) -> Result<Vec<Source>> {
        let places = self.places.clone();
        blocking(move || {
            let source = |agent, folder: Option<PathBuf>, talks: usize| Source {
                agent,
                found: folder.as_ref().is_some_and(|folder| folder.is_dir()),
                folder: folder.map(|folder| folder.display().to_string()),
                talks,
            };
            let claude = places.claude.map(|root| root.join("projects"));
            let codex = places.codex;
            let in_claude = claude.as_deref().map_or(0, count_sessions);
            let in_codex = codex.as_deref().map_or(0, |root| codex::files(root).len());
            vec![
                source(Agent::Claude, claude, in_claude),
                source(Agent::Codex, codex, in_codex),
            ]
        })
        .await
    }

    /// Everything said in a conversation that was found before.
    pub async fn transcript(&self, agent: Agent, id: &str) -> Result<Vec<Said>> {
        let path = self.latest(agent, id)?.entry.path;
        Ok(blocking(move || transcript::read(&path, agent, false)).await??)
    }

    /// The conversations in which all of `wanted` was said, with the words around
    /// one place. `wanted` is in small letters.
    pub async fn search<'a>(
        &self,
        talks: &'a [Talk],
        wanted: Vec<String>,
    ) -> Result<Vec<(&'a Talk, String)>> {
        let wanted = Arc::new(wanted);
        let mut found = Vec::new();
        for group in talks.chunks(PARALLEL_FILES) {
            let mut tasks = Vec::new();
            for talk in group {
                let path = self.latest(talk.agent, &talk.id)?.entry.path;
                let (agent, wanted) = (talk.agent, wanted.clone());
                let search = move || mention(&transcript::read(&path, agent, false).ok()?, &wanted);
                tasks.push((talk, tokio::task::spawn_blocking(search)));
            }
            for (talk, task) in tasks {
                // One damaged or vanished file does not stop the others.
                if let Ok(Some(quote)) = task.await {
                    found.push((talk, quote));
                }
            }
        }
        Ok(found)
    }

    /// Where a conversation that was found before was held.
    pub fn folder(&self, agent: Agent, id: &str) -> Result<PathBuf> {
        Ok(self.latest(agent, id)?.folder)
    }

    fn latest(&self, agent: Agent, id: &str) -> Result<Known> {
        let fits = |known: &&Known| {
            let talk = known.talk.as_ref();
            known.entry.agent == agent && talk.is_some_and(|talk| talk.id == id)
        };
        // A conversation that was moved has two files. The newer one counts.
        let all = self.lock();
        let latest = all
            .values()
            .filter(fits)
            .max_by_key(|known| known.entry.changed);
        latest
            .cloned()
            .ok_or_else(|| EngineError::new("unknown_talk", id))
    }

    fn remembered(&self, entry: &Entry, wanted: &[Place]) -> Option<Known> {
        let known = self.lock().get(&entry.path).cloned()?;
        let enough = known.whole || !may_belong(Some(&known.folder), wanted);
        (known.entry == *entry && enough).then_some(known)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, Known>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How many conversations of Claude there are, without opening one.
fn count_sessions(projects: &Path) -> usize {
    let list = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
    list(projects)
        .flat_map(|project| list(&project.path()))
        .filter(|item| {
            item.path()
                .extension()
                .is_some_and(|ending| ending == "jsonl")
        })
        .count()
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    let result = tokio::task::spawn_blocking(work).await;
    result.map_err(|error| EngineError::new("io_failed", error.to_string()))
}

fn read(entry: Entry, wanted: &[Place]) -> Option<Known> {
    let result = match entry.agent {
        Agent::Claude => claude::read(&entry.path, wanted),
        Agent::Codex => codex::read(&entry.path, wanted),
    };
    match result {
        Ok((folder, talk)) => Some(Known {
            whole: may_belong(Some(&folder), wanted),
            entry,
            folder,
            talk: talk.map(Arc::new),
        }),
        Err(error) => {
            tracing::warn!(file = %entry.path.display(), %error, "conversation skipped");
            None
        }
    }
}

fn entry(path: PathBuf, agent: Agent) -> Option<Entry> {
    let data = std::fs::metadata(&path).ok()?;
    data.is_file().then(|| Entry {
        size: data.len(),
        changed: data.modified().ok(),
        agent,
        path,
    })
}

/// Calls `line` for every line. Stops when it returns `false`.
fn each_line(
    source: impl std::io::Read,
    mut line: impl FnMut(&str) -> bool,
) -> std::io::Result<()> {
    let mut reader = BufReader::with_capacity(256 * 1024, source);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        if reader.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(());
        }
        // The last line may be half written. It comes with the next scan.
        if let Ok(text) = std::str::from_utf8(&bytes)
            && !line(text)
        {
            return Ok(());
        }
    }
}

/// The same for a file, which may be packed.
fn each_line_of(path: &Path, line: impl FnMut(&str) -> bool) -> std::io::Result<()> {
    let file = open(path)?;
    if path.extension().is_some_and(|ending| ending == "zst") {
        let file = StreamingDecoder::new(file).map_err(std::io::Error::other)?;
        return each_line(file, line);
    }
    each_line(file, line)
}

fn open(path: &Path) -> std::io::Result<File> {
    File::open(path)
}
