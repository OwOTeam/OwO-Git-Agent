//! What the files of the agents say, before the files are compared with each
//! other. The words in here are only for comparing. They never leave the
//! program and are never written to a log.

use std::collections::{BTreeMap, BTreeSet};

use super::links::{Dispatch, Parent};
use super::names::Letter;
use super::presence::Open;
use super::{Act, What};
use crate::board::Agent;

/// One file, read to its end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Log {
    /// The one that answered last. Empty if nothing says so, like the others.
    pub model: String,
    pub branch: String,
    pub began_at: String,
    pub active_at: String,
    /// The first message, with everything the program put around it.
    pub opening: String,
    /// Without the name of the actor, which is the same for all.
    pub acts: Vec<Act>,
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
}

/// One actor with its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub agent: Agent,
    /// Of a helper: the conversation, `:`, and its own id.
    pub id: String,
    pub title: String,
    pub folder: String,
    /// The conversation a helper belongs to.
    pub helps: Option<String>,
    pub open: Option<Open>,
    /// As in [`crate::board::trash::Course`].
    pub answers: BTreeSet<String>,
    pub log: Log,
}

/// The helpers whose ids stand in the answers to the calls that sent them, and
/// who called.
pub(super) fn named_helpers(records: &[Record]) -> BTreeMap<String, &String> {
    let mut found = BTreeMap::new();
    for record in records {
        let talk = record.helps.as_ref().unwrap_or(&record.id);
        for act in &record.log.acts {
            if let What::Started {
                whom: Some(name), ..
            } = &act.what
            {
                found.insert(format!("{talk}:{name}"), &record.id);
            }
        }
    }
    found
}
