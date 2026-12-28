//! What the files of the agents say, before the files are compared with each
//! other. The words in here are only for comparing. They never leave the
//! program and are never written to a log.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::links::{Dispatch, Parent};
use super::names::Letter;
use super::presence::Open;
use super::quotes::Quote;
use super::{Act, What};
use crate::board::Agent;
use crate::board::trash::Cause;

/// How the work on a request came to rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closing {
    /// The agent has said its last words. If they are a question, they are in
    /// here, short and without secrets.
    Said { question: Option<String> },
    /// The user stopped it.
    Stopped,
    /// The service answered with an error.
    Broke(Cause),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    pub at: String,
    pub how: Closing,
}

/// What was said, short and without secrets. Only given to somebody who opens
/// one conversation, and never written to a log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    /// The first message.
    pub opening: String,
    /// By the agent, in the order of time.
    pub said: Vec<Quote>,
    /// Messages, requests and instructions, by the act they belong to.
    pub acts: BTreeMap<String, String>,
}

/// One file, read to its end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Log {
    /// Input of the last request in this file, including cache reads and writes.
    /// Unknown after compaction until the next request reports usage.
    pub context_tokens: Option<u64>,
    /// The one that answered last. Empty if nothing says so, like the others.
    pub model: String,
    pub branch: String,
    pub began_at: String,
    pub active_at: String,
    /// The first message, with everything the program put around it.
    pub opening: String,
    /// Shared with whoever reads on in the file, and with everybody who asks.
    pub acts: Vec<Arc<Act>>,
    /// Calls that start conversations of their own.
    pub dispatches: Vec<Dispatch>,
    /// Calls that start helpers. Their ids are only known when they are done.
    pub helpers: Vec<Dispatch>,
    /// What the program calls the conversations that were started, by call.
    pub started: BTreeMap<String, String>,
    pub sent: Vec<Letter>,
    pub received: Vec<Letter>,
    /// If the file itself names it.
    pub parent: Option<Parent>,
    /// The step of the task list that is worked on.
    pub step: Option<String>,
    /// Where the agent came to rest, in the order of time.
    pub endings: Vec<Ending>,
    /// Calls that failed because the disk is full.
    pub full: BTreeSet<String>,
    /// Seconds after which a call in the background is ended in any case.
    pub limits: BTreeMap<String, i64>,
    /// There were commands of which the record does not say how they went on.
    /// Any of them can have been in the background.
    pub unsaid: bool,
    pub words: Arc<Words>,
}

/// One actor with its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub agent: Agent,
    /// Claude Code's helper files use the conversation, `:`, and their own id.
    pub id: String,
    pub title: String,
    pub folder: String,
    /// The conversation a helper belongs to.
    pub helps: Option<String>,
    pub open: Option<Open>,
    /// When the program was started that has the conversation open now, in
    /// seconds. Whatever ran in the background before that ended with the old one.
    pub since: Option<i64>,
    /// As in [`crate::board::trash::Course`].
    pub answers: BTreeSet<String>,
    pub log: Arc<Log>,
    /// Ids of the older records that belong to it, the oldest first. Only
    /// [`super::whole`] knows them, and the next one.
    pub before: Vec<String>,
    /// What happened up to this moment was left out, because it belongs to the
    /// conversation this one was copied from. Empty if nothing was.
    pub copied_until: String,
}

impl Record {
    /// Also by the id of an older record.
    pub fn is(&self, id: &str) -> bool {
        self.id == id || self.before.iter().any(|one| one == id)
    }

    /// The part in front of the names of its helpers. The file of a helper stays
    /// where it is, also when its conversation goes on in a new record.
    pub(super) fn talk(&self) -> &str {
        let Some(talk) = &self.helps else {
            return &self.id;
        };
        self.id.split_once(':').map_or(talk, |(file, _)| file)
    }
}

/// The same records without anything that is shared, to compare with.
#[cfg(test)]
pub(super) fn apart(records: &[Record]) -> Vec<Record> {
    let mut records = records.to_vec();
    for record in &mut records {
        for act in &mut Arc::make_mut(&mut record.log).acts {
            *act = Arc::new(Act::clone(act));
        }
    }
    records
}

/// The helpers whose ids stand in the answers to the calls that sent them, and
/// who called.
pub(super) fn named_helpers(records: &[Record]) -> BTreeMap<String, &String> {
    let helpers: BTreeMap<&str, &String> = records
        .iter()
        .filter(|record| record.helps.is_some())
        .flat_map(|record| {
            record
                .before
                .iter()
                .chain([&record.id])
                .map(move |id| (id.as_str(), &record.id))
        })
        .collect();
    let mut found = BTreeMap::new();
    for record in records
        .iter()
        .filter(|record| record.agent == Agent::Claude)
    {
        let talk = record.talk();
        for act in &record.log.acts {
            let What::Started {
                whom: Some(name), ..
            } = &act.what
            else {
                continue;
            };
            let local = format!("{talk}:{name}");
            let helper = helpers.get(&name[..]).or_else(|| helpers.get(&local[..]));
            if let Some(helper) = helper {
                found.insert((*helper).clone(), &record.id);
            }
        }
    }
    found
}
