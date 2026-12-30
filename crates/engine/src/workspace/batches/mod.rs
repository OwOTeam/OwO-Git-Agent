//! Several pieces of work, begun one after the other as ordinary tasks
//! (ADR-0084). The rules are in `domain/batch`; here they meet the files, Git
//! and the tasks.

mod begin;
mod make;
mod note;
#[cfg(all(test, unix))]
mod tests;
mod view;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::batch::{Batch, Draft, Known, Refusal, Taken};
use owo_git_domain::hidden::revealed;
use owo_git_domain::redact::hidden;
use owo_git_domain::task::State;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use note::Note;
pub use view::BatchView;

use super::board::{fingerprint_now, now};
use super::tasks::startup::obstacle;
use super::{Task, TaskSummary, Workspace, lock};
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::store::{Home, read_json, write_json};

const MOST_BATCHES: usize = 100;

pub(super) struct Batches {
    folder: PathBuf,
    /// Held while a file is read and written, and never while anybody waits
    /// for Git, for an agent or for the lock of a project.
    memory: Mutex<Memory>,
    looked: Mutex<HashMap<String, Looked>>,
    news: Notify,
}

#[derive(Default)]
pub(super) struct Memory {
    /// Projects whose file was read since the program was started.
    opened: BTreeSet<String>,
    /// Projects in which an item may still follow another one.
    going: BTreeSet<String>,
    /// What has happened, but could not be written down yet, such as on a full
    /// disk. Whoever reads a file gets it together with these.
    notes: Vec<(String, Note)>,
}

/// Which commits belong to HEAD. It stays true as long as HEAD does not move.
#[derive(Clone, Default)]
struct Looked {
    head: String,
    commits: BTreeMap<String, bool>,
}

/// All lists of one project, latest first.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shelf {
    batches: Vec<Batch>,
}

impl Shelf {
    fn find(&mut self, id: &str) -> Result<&mut Batch> {
        let found = self.batches.iter_mut().find(|batch| batch.id == id);
        found.ok_or_else(|| EngineError::new("unknown_batch", id))
    }

    /// The same, if nobody has changed it since a page has read it.
    fn find_seen(&mut self, id: &str, version: u64) -> Result<&mut Batch> {
        let batch = self.find(id)?;
        if batch.version != version {
            return Err(EngineError::code("file_changed"));
        }
        Ok(batch)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchChange {
    /// As the page has seen it.
    pub version: u64,
    pub batch: Draft,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchStart {
    pub version: u64,
    /// Only this one, and at once. Without it, everything in its order.
    #[serde(default)]
    pub item: Option<u32>,
    #[serde(default)]
    pub seen: Vec<SeenItem>,
}

/// What the user had on screen for one item when they pressed "start".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeenItem {
    pub item: u32,
    /// The command as it was shown. It counts as confirmed.
    #[serde(default)]
    pub check: Option<String>,
    /// What the project and the settings decide, if nothing was chosen.
    #[serde(default)]
    pub model: Option<AgentModel>,
    /// The receipt from the preview of a route.
    #[serde(default)]
    pub route: Option<String>,
}

/// For people: nothing in it is invisible, and no secret can be read.
fn shown(text: &str) -> String {
    hidden(&revealed(text))
}

impl From<Refusal> for EngineError {
    fn from(refusal: Refusal) -> Self {
        EngineError::new(refusal.code, shown(&refusal.about))
    }
}

impl Batches {
    pub fn new(home: &Home) -> Self {
        Batches {
            folder: home.data.join("batches"),
            memory: Mutex::default(),
            looked: Mutex::default(),
            news: Notify::new(),
        }
    }

    /// Something has ended, so perhaps something else can begin.
    pub fn look(&self) {
        self.news.notify_one();
    }

    fn hold(&self) -> MutexGuard<'_, Memory> {
        lock(&self.memory)
    }

    fn file(&self, project: &str) -> PathBuf {
        self.folder.join(format!("{project}.json"))
    }

    /// What was going on when the program was closed does not go on by itself.
    /// That is written down before anybody else reads it.
    fn read(&self, memory: &mut Memory, project: &str) -> Result<Shelf> {
        let mut shelf: Shelf = read_json(&self.file(project))?.unwrap_or_default();
        if !memory.opened.contains(project) {
            let mut is_changed = false;
            for batch in &mut shelf.batches {
                is_changed |= batch.interrupt();
            }
            if is_changed {
                self.write(memory, project, &shelf)?;
            }
            memory.opened.insert(project.to_owned());
        }
        for (_, note) in memory.notes.iter().filter(|(of, _)| of == project) {
            note.apply(&mut shelf.batches);
        }
        Ok(shelf)
    }

    /// `shelf` was read with everything that is noted for it.
    fn write(&self, memory: &mut Memory, project: &str, shelf: &Shelf) -> Result<()> {
        write_json(&self.file(project), shelf)?;
        memory.notes.retain(|(of, _)| of != project);
        Ok(())
    }

    /// For what has happened and cannot be taken back. If the file cannot be
    /// written, it still counts, and `watch_batches` tries again.
    fn keep(&self, memory: &mut Memory, project: &str, note: Note) -> Result<()> {
        memory.notes.push((project.to_owned(), note));
        let written = self
            .read(memory, project)
            .and_then(|shelf| self.write(memory, project, &shelf));
        if written.is_err() {
            memory.going.insert(project.to_owned());
            self.look();
        }
        written
    }
}

impl Workspace {
    /// Latest first.
    pub async fn batches(&self, id: &str) -> Result<Vec<BatchView>> {
        let project = self.project(id)?.id;
        let shelf = {
            let mut memory = self.batches.hold();
            self.batches.read(&mut memory, &project)?
        };
        let seen = self.ask_git(&project, &shelf.batches).await;
        let views = shelf.batches.iter();
        Ok(views
            .map(|batch| self.view_of(&project, batch, &seen))
            .collect())
    }

    async fn batch(&self, project: &str, id: &str) -> Result<BatchView> {
        let batch = {
            let mut memory = self.batches.hold();
            let mut shelf = self.batches.read(&mut memory, project)?;
            shelf.find(id)?.clone()
        };
        let seen = self.ask_git(project, std::slice::from_ref(&batch)).await;
        Ok(self.view_of(project, &batch, &seen))
    }

    /// Only writes the list down. Nothing begins.
    pub async fn new_batch(&self, id: &str, draft: Draft) -> Result<BatchView> {
        let project = self.project(id)?.id;
        let batch = draft.into_batch(fingerprint_now(&project), now())?;
        let id = batch.id.clone();
        {
            let mut memory = self.batches.hold();
            let mut shelf = self.batches.read(&mut memory, &project)?;
            if shelf.batches.len() >= MOST_BATCHES {
                return Err(EngineError::code("batches_full"));
            }
            shelf.batches.insert(0, batch);
            self.batches.write(&mut memory, &project, &shelf)?;
        }
        self.batch(&project, &id).await
    }

    pub async fn change_batch(
        &self,
        id: &str,
        batch: &str,
        change: BatchChange,
    ) -> Result<BatchView> {
        let project = self.project(id)?.id;
        {
            let mut memory = self.batches.hold();
            let mut shelf = self.batches.read(&mut memory, &project)?;
            let found = shelf.find_seen(batch, change.version)?;
            let (known, _) = self.known(&project, found, &Known::default());
            found.revise(change.batch, &known, now())?;
            self.batches.write(&mut memory, &project, &shelf)?;
        }
        // With another order or more room, something may begin now.
        self.batches.look();
        self.batch(&project, batch).await
    }

    /// Only the list goes. The tasks stay, and those at work go on. One that is
    /// just beginning is not wanted any more, see `conclude`.
    pub fn remove_batch(&self, id: &str, batch: &str, version: u64) -> Result<()> {
        let project = self.project(id)?.id;
        let mut memory = self.batches.hold();
        let mut shelf = self.batches.read(&mut memory, &project)?;
        shelf.find_seen(batch, version)?;
        shelf.batches.retain(|one| one.id != batch);
        self.batches.write(&mut memory, &project, &shelf)
    }

    /// What Git says about the project, for all of its lists. The tasks come
    /// later, because they change more often.
    async fn ask_git(&self, project: &str, batches: &[Batch]) -> Known {
        let mut seen = Known {
            merged: self.merged_commits(project, batches).await,
            ..Known::default()
        };
        if batches.iter().any(Batch::can_follow)
            && let Ok(repo) = self.project(project)
        {
            // If Git cannot say, making the task fails with the reason.
            seen.obstacle = obstacle(&Git::new(&repo.path)).await.unwrap_or_default();
        }
        seen
    }

    /// The tasks of a batch as they are now, together with what Git has said.
    fn known(
        &self,
        project: &str,
        batch: &Batch,
        seen: &Known,
    ) -> (Known, BTreeMap<u32, TaskSummary>) {
        let mut known = seen.clone();
        let mut tasks = BTreeMap::new();
        for (item, course) in &batch.courses {
            let Some(task) = &course.task else { continue };
            match self.live_task(project, task) {
                Ok(live) => {
                    let summary = live.summary();
                    known.tasks.insert(*item, summary.state);
                    tasks.insert(*item, summary);
                }
                Err(error) if error.code == "unknown_task" => {}
                // It is there, but nobody can read it. That is not "removed".
                Err(_) => {
                    known.tasks.insert(*item, State::Failed);
                }
            }
        }
        (known, tasks)
    }

    /// Which accepted commits the project has by now. Accepting a task only
    /// puts its work on a branch. If Git cannot say, the answer is no.
    async fn merged_commits(&self, project: &str, batches: &[Batch]) -> BTreeSet<String> {
        let courses = batches.iter().flat_map(|batch| batch.courses.values());
        let taken = courses.filter_map(|course| course.taken.as_ref());
        let commits: BTreeSet<String> = taken.filter_map(|taken| taken.commit.clone()).collect();
        if commits.is_empty() {
            return commits;
        }
        let Ok(repo) = self.project(project) else {
            return BTreeSet::new();
        };
        let git = Git::new(&repo.path);
        let Some(head) = git.head().await else {
            return BTreeSet::new();
        };
        let known = lock(&self.batches.looked).get(project).cloned();
        let mut looked = known.filter(|known| known.head == head).unwrap_or(Looked {
            head: head.clone(),
            commits: BTreeMap::new(),
        });
        for commit in &commits {
            if !looked.commits.contains_key(commit)
                && let Ok(is_there) = git.is_in_head(commit).await
            {
                looked.commits.insert(commit.clone(), is_there);
            }
        }
        // Whatever moved in between belongs to neither of the two.
        if git.head().await.as_deref() != Some(&head) {
            return BTreeSet::new();
        }
        let is_merged = |commit: &String| looked.commits.get(commit) == Some(&true);
        let merged = commits.into_iter().filter(is_merged).collect();
        lock(&self.batches.looked).insert(project.to_owned(), looked);
        merged
    }

    /// Called just before a task counts as accepted. `tip` is the end of its
    /// branch. The task does not fail because of this: without the note, the
    /// next item waits until the user starts it by hand.
    pub(super) fn note_accepted(&self, project: &str, task: &Task, tip: Option<String>) {
        if task.tree.is_some() && tip.is_none() {
            tracing::warn!(task = %task.id, "no commit found for an accepted task");
            return;
        }
        let commit = tip.filter(|tip| Some(tip) != task.beginning.head.as_ref());
        let mut memory = self.batches.hold();
        let is_listed = self.batches.read(&mut memory, project).map(|shelf| {
            let mut courses = shelf.batches.iter().flat_map(|it| it.courses.values());
            courses.any(|course| course.task.as_ref() == Some(&task.id))
        });
        let noted = match is_listed {
            Ok(false) => return,
            Ok(true) => {
                let note = Note::Accepted {
                    task: task.id.clone(),
                    taken: Taken { commit },
                };
                self.batches.keep(&mut memory, project, note)
            }
            Err(error) => Err(error),
        };
        if let Err(error) = noted {
            tracing::warn!(code = error.code, task = %task.id, "accepted, but not written into its list");
        }
    }
}
