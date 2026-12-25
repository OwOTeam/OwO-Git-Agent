//! Looks for secrets in what is already committed, and stays at it until the
//! ones that were pushed are replaced. See ADR-0031.
//!
//! `record` is what is known about a project, `look` finds things out, `alarm`
//! tells the user, and `view` is what the user sees and answers.

mod alarm;
mod look;
mod record;
mod view;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use owo_git_domain::model::Language;
use tokio::sync::Notify;

pub use alarm::Alarm;
pub use view::{LeakView, Leaked, LeaksView, PlaceView, Progress};

use super::{Workspace, lock};
use crate::error::Result;
use crate::speak::Speaker;
use crate::store::{Home, read_json, write_json};
use record::Record;

pub(super) struct Leaks {
    folder: PathBuf,
    records: Mutex<HashMap<String, Record>>,
    queue: Mutex<Queue>,
    /// Somebody put a project into the queue.
    wake: Notify,
    /// The program is about to end.
    ended: Notify,
    /// By project, in milliseconds. Not written down: it would mean a new file
    /// every few minutes only to say that nothing has happened.
    looked_at: Mutex<HashMap<String, u64>>,
    /// Since when a page could have told the user.
    waiting_since: Mutex<Option<Instant>>,
    /// The language of the interface, as the last page had it.
    language: Mutex<Option<Language>>,
    speaker: Speaker,
}

#[derive(Default)]
struct Queue {
    /// With whether the user asked for it.
    waiting: VecDeque<(String, bool)>,
    current: Option<String>,
}

impl Leaks {
    pub(super) fn new(home: &Home) -> Self {
        Leaks {
            folder: home.data.join("leaks"),
            records: Mutex::default(),
            queue: Mutex::default(),
            wake: Notify::new(),
            ended: Notify::new(),
            looked_at: Mutex::default(),
            waiting_since: Mutex::default(),
            language: Mutex::default(),
            speaker: Speaker::of(home),
        }
    }

    /// Reads or changes what is known about a project. The file is written only
    /// if something is different afterwards.
    fn record<T>(&self, id: &str, change: impl FnOnce(&mut Record) -> T) -> Result<T> {
        let file = self.folder.join(format!("{id}.json"));
        let mut records = lock(&self.records);
        if !records.contains_key(id) {
            records.insert(id.to_owned(), read_json(&file)?.unwrap_or_default());
        }
        let record = records.entry(id.to_owned()).or_default();
        let before = record.clone();
        let result = change(record);
        if *record != before
            && let Err(error) = write_json(&file, record)
        {
            *record = before;
            return Err(error);
        }
        Ok(result)
    }

    fn next(&self) -> Option<(String, bool)> {
        let mut queue = lock(&self.queue);
        let next = queue.waiting.pop_front();
        queue.current = next.as_ref().map(|(id, _)| id.clone());
        next
    }

    /// It is this project's turn, or will be.
    fn is_at(&self, id: &str) -> bool {
        let queue = lock(&self.queue);
        queue.current.as_deref() == Some(id) || queue.waiting.iter().any(|(one, _)| one == id)
    }
}

impl Workspace {
    /// Looks at the history of a project soon. What the user asked for comes
    /// first, and also if looking by itself is turned off.
    pub fn look_back(&self, id: &str, asked: bool) {
        let id = &self.project_id(id);
        {
            let mut queue = lock(&self.leaks.queue);
            let known = queue.waiting.iter().position(|(one, _)| one == id);
            let earlier = known.and_then(|at| queue.waiting.remove(at));
            let asked = asked || earlier.is_some_and(|(_, asked)| asked);
            if asked {
                queue.waiting.push_front((id.to_owned(), true));
            } else {
                queue.waiting.push_back((id.to_owned(), false));
            }
        }
        self.leaks.wake.notify_one();
    }

    /// Another program in place of the one that shows messages, for tests.
    pub(super) fn speaker(&self) -> &Speaker {
        &self.leaks.speaker
    }

    pub fn with_speaker(mut self, program: &Path) -> Self {
        self.leaks.speaker = Speaker::through(program);
        self
    }
}
