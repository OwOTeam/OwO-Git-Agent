//! Reads what is new in the records. That happens only when somebody looks at
//! the usage, in the background, one file after the other, the latest first.

use std::collections::{BTreeSet, HashMap};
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
use crate::error::Result;
use crate::store::{read_json, write_json};
use crate::talks::Record;

/// The page asks for several things at once.
const FRESH: Duration = Duration::from_secs(1);
/// Usually little is new, and then the answer has it already.
const PATIENCE: Duration = Duration::from_millis(300);

/// Says that nobody reads any more, however the reading ended. Also if whoever
/// wanted it is gone before it began.
struct Reading(Arc<Workspace>);

impl Drop for Reading {
    fn drop(&mut self) {
        let progress = &self.0.talk_usage.progress;
        progress.send_modify(|progress| progress.running = false);
    }
}

/// Which conversations are tasks of this program.
#[derive(Default)]
pub(super) struct Ours {
    /// `None` until somebody asks.
    talks: Option<BTreeSet<String>>,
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
        let is_fresh = lock(&usage.last)
            .as_ref()
            .is_some_and(|(at, read)| at.elapsed() < FRESH && read == agents);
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
            let reading = Reading(Arc::clone(self));
            let round = usage.round.load(Ordering::Relaxed);
            let folders = self.folders_of_projects().await;
            let agents = agents.to_vec();
            tokio::task::spawn_blocking(move || {
                let workspace = &reading.0;
                match workspace.read_records(round, &agents, &folders) {
                    Ok(true) => {
                        *lock(&workspace.talk_usage.last) = Some((Instant::now(), agents));
                    }
                    Ok(false) => tracing::info!("stopped counting conversations"),
                    Err(error) => tracing::warn!(%error, "conversations not counted"),
                }
            });
        }
        let ended = progress.wait_for(|progress| !progress.running);
        drop(tokio::time::timeout(PATIENCE, ended).await);
    }

    /// Returns false if it was stopped.
    fn read_records(
        &self,
        round: u64,
        agents: &[Agent],
        folders: &[(PathBuf, String)],
    ) -> Result<bool> {
        let usage = &self.talk_usage;
        let begun = Instant::now();
        // Before any record: an answer of a task must never look like another.
        usage.find_tasks(&self.home.data.join("tasks"));
        let since = kept_since();
        let mut waiting: Vec<(Agent, Record)> = Vec::new();
        for agent in agents {
            let records = self.boards.library.all_records(*agent);
            let mut shelves = lock(&usage.shelves);
            if !usage.is_at(round) {
                return Ok(false);
            }
            if !shelves.contains_key(agent) {
                shelves.insert(*agent, Shelf::open(usage.folder_of(*agent), since)?);
            }
            let Some(shelf) = shelves.get_mut(agent) else {
                continue;
            };
            shelf.retain(&records.iter().map(|record| &*record.key).collect());
            let new = records.into_iter();
            let new = new.filter(|record| !record.is_counted(shelf.place(&record.key)));
            waiting.extend(new.map(|record| (*agent, record)));
        }
        let all = waiting.len();
        usage.progress.send_modify(|progress| progress.all = all);
        for (agent, record) in waiting {
            if !self.read_record(round, agent, record, since, folders)? {
                return Ok(false);
            }
            usage.progress.send_modify(|progress| progress.done += 1);
        }
        if all > 0 {
            let took = begun.elapsed().as_millis() as u64;
            tracing::info!(records = all, took, "conversations counted");
        }
        Ok(true)
    }

    /// The numbers are only kept if nobody has said stop meanwhile, such as by
    /// taking the permission back.
    fn read_record(
        &self,
        round: u64,
        agent: Agent,
        record: Record,
        since: i64,
        folders: &[(PathBuf, String)],
    ) -> Result<bool> {
        let usage = &self.talk_usage;
        let known = lock(&usage.shelves)
            .get(&agent)
            .and_then(|shelf| shelf.place(&record.key).cloned());
        let read = record.rest(known.as_ref());
        let (mut portions, counted) = match record.count(known, since, || usage.is_at(round)) {
            Ok(Some(found)) => found,
            Ok(None) => return Ok(false),
            // One damaged or vanished file does not stop the others.
            Err(error) => {
                tracing::warn!(%error, "record not counted");
                return Ok(true);
            }
        };
        for portion in &mut portions {
            portion.held.project = owner(folders, Path::new(&portion.held.folder));
        }
        let mut shelves = lock(&usage.shelves);
        let Some(shelf) = shelves.get_mut(&agent).filter(|_| usage.is_at(round)) else {
            return Ok(false);
        };
        shelf.keep(record.key, portions, counted, read)?;
        Ok(true)
    }
}

impl TalkUsage {
    /// Whoever reads for another round has to stop.
    fn is_at(&self, round: u64) -> bool {
        self.round.load(Ordering::Relaxed) == round
    }

    /// Conversations of tasks, also of projects that are not in the list any
    /// more: their usage stays in the ledger.
    fn find_tasks(&self, folder: &Path) {
        let list = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
        let mut found = Vec::new();
        for project in list(folder) {
            for file in list(&project.path()) {
                let (path, data) = (file.path(), file.metadata());
                let Ok(changed) = data.and_then(|data| data.modified()) else {
                    continue;
                };
                if lock(&self.ours).seen.get(&path) == Some(&changed) {
                    continue;
                }
                let text = std::fs::read(&path).unwrap_or_default();
                let task = serde_json::from_slice::<TaskFile>(&text);
                found.extend(task.ok().and_then(|task| task.content.conversation));
                lock(&self.ours).seen.insert(path, changed);
            }
        }
        self.know(found);
    }

    /// Remembers that these are conversations of tasks, whatever becomes of the
    /// files of the tasks.
    pub fn know(&self, talks: Vec<String>) {
        let file = self.folder.join("tasks.json");
        let mut ours = lock(&self.ours);
        let known = ours.talks.get_or_insert_with(|| {
            let known = read_json(&file).inspect_err(|error| {
                tracing::warn!(%error, "tasks among the conversations are looked up again");
            });
            known.ok().flatten().unwrap_or_default()
        });
        let before = known.len();
        known.extend(talks);
        if known.len() > before
            && let Err(error) = write_json(&file, known)
        {
            tracing::warn!(%error, "conversation of a task not written down");
        }
    }

    pub fn tasks(&self) -> BTreeSet<String> {
        lock(&self.ours).talks.clone().unwrap_or_default()
    }
}
