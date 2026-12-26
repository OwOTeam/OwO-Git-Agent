//! Reads what is new in the records. That happens only when somebody looks at
//! the usage, in the background, one file after the other, the latest first.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::fs::DirEntry;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime};

use owo_git_domain::board::Agent;
use serde::Deserialize;

use super::super::lamps::owner;
use super::super::{Workspace, lock};
use super::shelf::Shelf;
use super::{Progress, TalkUsage, kept_since};
use crate::error::{EngineError, Result};
use crate::store::{read_json, write_json};
use crate::talks::Record;

/// The page asks for several things at once.
const FRESH: Duration = Duration::from_secs(1);
/// Usually little is new, and then the answer has it already.
const PATIENCE: Duration = Duration::from_millis(300);

/// Of whom the numbers are missing or wrong, and how many records could not be
/// read.
pub(super) type Trouble = (BTreeSet<Agent>, usize);

/// How a reading ended that nobody stopped.
#[derive(Clone)]
pub(super) struct Ended {
    at: Instant,
    round: u64,
    agents: Vec<Agent>,
    pub trouble: Trouble,
}

/// Somebody reads. However that ends, it says so when it is dropped, also if
/// whoever wanted it is gone before it began.
struct Reading {
    workspace: Arc<Workspace>,
    round: u64,
    agents: Vec<Agent>,
    /// `None` until everything is read.
    trouble: Option<Trouble>,
}

impl Reading {
    fn run(&mut self, folders: &[(PathBuf, String)]) {
        let workspace = &self.workspace;
        self.trouble = workspace.read_records(self.round, &self.agents, folders);
        if self.trouble.is_none() {
            tracing::info!("stopped counting conversations");
        }
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        let usage = &self.workspace.talk_usage;
        let agents = std::mem::take(&mut self.agents);
        let broken = || std::thread::panicking().then(|| (agents.iter().copied().collect(), 0));
        let trouble = self.trouble.take().or_else(broken);
        let ended = trouble.map(|trouble| Ended {
            at: Instant::now(),
            round: self.round,
            agents,
            trouble,
        });
        *lock(&usage.last) = ended;
        usage
            .progress
            .send_modify(|progress| progress.running = false);
    }
}

/// What became of one record.
enum Read {
    Counted,
    Failed,
    /// Somebody said stop.
    Stopped,
}

/// Which conversations are tasks of this program.
#[derive(Default)]
pub(super) struct Ours {
    talks: BTreeSet<String>,
    /// The file with those of earlier times was read. Before that, it must not
    /// be written: tasks that are deleted stand nowhere else.
    is_loaded: bool,
    /// Some of them are not in the file yet.
    is_new: bool,
    /// When each file of a task was read.
    seen: HashMap<PathBuf, SystemTime>,
}

/// The part of the file of a task that is needed here.
#[derive(Deserialize)]
struct TaskFile {
    content: TaskPart,
}

#[derive(Deserialize)]
struct TaskPart {
    #[serde(default)]
    conversation: Option<String>,
}

impl Workspace {
    /// Begins to read unless somebody does, and waits a moment for the end.
    pub(super) async fn count_talks(self: &Arc<Self>, agents: &[Agent]) {
        let usage = &self.talk_usage;
        let last = usage.ended(agents);
        let is_fresh = last.is_some_and(|last| last.at.elapsed() < FRESH);
        let mut progress = usage.progress.subscribe();
        let begins = !is_fresh
            && usage.progress.send_if_modified(|progress| {
                let begins = !progress.running;
                if begins {
                    *progress = Progress {
                        running: true,
                        ..Progress::default()
                    };
                }
                begins
            });
        if begins {
            let mut reading = Reading {
                workspace: Arc::clone(self),
                round: usage.round.load(Ordering::Relaxed),
                agents: agents.to_vec(),
                trouble: None,
            };
            let folders = self.folders_of_projects().await;
            tokio::task::spawn_blocking(move || reading.run(&folders));
        }
        let ended = progress.wait_for(|progress| !progress.running);
        drop(tokio::time::timeout(PATIENCE, ended).await);
    }

    /// Returns nothing if it was stopped. What goes wrong with one agent does
    /// not stop the other.
    fn read_records(
        &self,
        round: u64,
        agents: &[Agent],
        folders: &[(PathBuf, String)],
    ) -> Option<Trouble> {
        let usage = &self.talk_usage;
        let begun = Instant::now();
        // Before any record: an answer of a task must never look like another.
        // If some of the tasks are not known, that can happen to any agent.
        let knows_tasks = usage.find_tasks(&self.home.data.join("tasks"));
        let mut failed: BTreeSet<Agent> = BTreeSet::new();
        let mut waiting: Vec<(Agent, Record)> = Vec::new();
        for agent in agents {
            match self.new_records(round, *agent) {
                Ok(Some(new)) => waiting.extend(new.into_iter().map(|record| (*agent, record))),
                Ok(None) => return None,
                Err(error) => {
                    tracing::warn!(%error, "conversations not counted");
                    failed.insert(*agent);
                }
            }
        }
        let (all, mut unread) = (waiting.len(), 0);
        usage.progress.send_modify(|progress| progress.all = all);
        let mut owners = HashMap::new();
        let mut project = |folder: &str| -> Option<String> {
            let find = || owner(folders, Path::new(folder));
            let known = owners.entry(folder.to_owned()).or_insert_with(find);
            known.clone()
        };
        for (agent, record) in waiting {
            if !failed.contains(&agent) {
                match self.read_record(round, agent, record, &mut project) {
                    Ok(Read::Counted) => {}
                    Ok(Read::Failed) => unread += 1,
                    Ok(Read::Stopped) => return None,
                    // The next look opens the numbers again, and reads on.
                    Err(error) => {
                        tracing::warn!(%error, "usage of conversations not written down");
                        failed.insert(agent);
                    }
                }
            }
            usage.progress.send_modify(|progress| progress.done += 1);
        }
        if all > 0 {
            let took = begun.elapsed().as_millis() as u64;
            tracing::info!(records = all, unread, took, "conversations counted");
        }
        if !knows_tasks {
            failed.extend(agents);
        }
        Some((failed, unread))
    }

    /// The records of an agent with something new. Returns nothing if somebody
    /// said stop.
    fn new_records(&self, round: u64, agent: Agent) -> Result<Option<Vec<Record>>> {
        let usage = &self.talk_usage;
        let records = self.boards.library.all_records(agent)?;
        let mut shelves = lock(&usage.shelves);
        // Under the lock: a "no" that comes later deletes what is opened here.
        // One that came before found nothing to delete, and so left no sign.
        if !usage.is_at(round) || !self.allowed_agents().contains(&agent) {
            return Ok(None);
        }
        let shelf = match shelves.entry(agent) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(place) => {
                place.insert(Shelf::open(usage.folder_of(agent), kept_since())?)
            }
        };
        shelf.retain(&records.iter().map(|record| &*record.key).collect());
        let new = records.into_iter();
        let new = new.filter(|record| !record.is_counted(shelf.place(&record.key)));
        Ok(Some(new.collect()))
    }

    /// The numbers are only kept if nobody has said stop meanwhile, such as by
    /// taking the permission back.
    fn read_record(
        &self,
        round: u64,
        agent: Agent,
        record: Record,
        project: &mut impl FnMut(&str) -> Option<String>,
    ) -> Result<Read> {
        let usage = &self.talk_usage;
        let known = lock(&usage.shelves)
            .get(&agent)
            .and_then(|shelf| shelf.place(&record.key).cloned());
        let size = record.rest(known.as_ref());
        let found = record.count(known, kept_since(), || usage.is_at(round));
        let (mut portions, counted) = match found {
            Ok(Some(found)) => found,
            Ok(None) => return Ok(Read::Stopped),
            // It was deleted a moment ago.
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Read::Counted),
            // One damaged file does not stop the others.
            Err(error) => {
                tracing::warn!(%error, "record not counted");
                return Ok(Read::Failed);
            }
        };
        for portion in &mut portions {
            portion.held.project = project(&portion.held.folder);
        }
        let mut shelves = lock(&usage.shelves);
        if !usage.is_at(round) {
            return Ok(Read::Stopped);
        }
        let Entry::Occupied(mut shelf) = shelves.entry(agent) else {
            return Err(EngineError::new("io_failed", "the numbers are closed"));
        };
        let kept = shelf.get_mut().keep(record.key, portions, counted, size);
        if kept.is_err() {
            shelf.remove();
        }
        kept.map(|()| Read::Counted)
    }
}

/// What lies in a folder. One that does not exist is empty.
fn list(folder: &Path) -> std::io::Result<Vec<DirEntry>> {
    match std::fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        items => items?.collect(),
    }
}

impl TalkUsage {
    /// Whoever reads for another round has to stop.
    fn is_at(&self, round: u64) -> bool {
        self.round.load(Ordering::Relaxed) == round
    }

    /// How the last reading for these agents ended, if it still counts.
    pub(super) fn ended(&self, agents: &[Agent]) -> Option<Ended> {
        let last = lock(&self.last).clone();
        last.filter(|last| self.is_at(last.round) && last.agents == agents)
    }

    /// Conversations of tasks, also of projects that are not in the list any
    /// more: their usage stays in the ledger. Returns whether all are known.
    fn find_tasks(&self, folder: &Path) -> bool {
        let mut found = Vec::new();
        let looked = self.look_at_tasks(folder, &mut found);
        if let Err(error) = &looked {
            tracing::warn!(%error, "not all tasks could be read");
        }
        // Both, also after an error.
        self.know(found) && looked.is_ok()
    }

    fn look_at_tasks(&self, folder: &Path, found: &mut Vec<String>) -> std::io::Result<()> {
        for project in list(folder)? {
            if !project.file_type()?.is_dir() {
                continue;
            }
            for file in list(&project.path())? {
                let path = file.path();
                let changed = std::fs::metadata(&path).and_then(|data| data.modified());
                let Ok(changed) = changed else { continue };
                if lock(&self.ours).seen.get(&path) == Some(&changed) {
                    continue;
                }
                let text = match std::fs::read(&path) {
                    Ok(text) => text,
                    Err(error) if error.kind() == ErrorKind::NotFound => continue,
                    Err(error) => return Err(error),
                };
                let task = serde_json::from_slice::<TaskFile>(&text);
                found.extend(task.ok().and_then(|task| task.content.conversation));
                lock(&self.ours).seen.insert(path, changed);
            }
        }
        Ok(())
    }

    /// Remembers that these are conversations of tasks, whatever becomes of the
    /// files of the tasks. Returns false if those of earlier times are not
    /// known: the file is left as it is then, and read again the next time.
    pub fn know(&self, talks: Vec<String>) -> bool {
        let file = self.folder.join("tasks.json");
        let mut ours = lock(&self.ours);
        if !ours.is_loaded {
            match read_json::<BTreeSet<String>>(&file) {
                Ok(known) => {
                    ours.talks.extend(known.unwrap_or_default());
                    ours.is_loaded = true;
                }
                Err(error) => {
                    tracing::warn!(%error, "tasks among the conversations not read");
                }
            }
        }
        let before = ours.talks.len();
        ours.talks.extend(talks);
        ours.is_new |= ours.talks.len() > before;
        if ours.is_loaded && ours.is_new {
            match write_json(&file, &ours.talks) {
                Ok(()) => ours.is_new = false,
                Err(error) => {
                    tracing::warn!(%error, "conversation of a task not written down");
                }
            }
        }
        ours.is_loaded
    }

    pub fn tasks(&self) -> BTreeSet<String> {
        lock(&self.ours).talks.clone()
    }
}
