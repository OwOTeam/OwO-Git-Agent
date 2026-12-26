//! What passed between two desks, each from a line in a record. The words are
//! not in here, only what kind it was.

use std::sync::Arc;

use serde::Serialize;

use super::merges::Merge;
use super::{Doing, Spell, State};
use crate::time::seconds;
use crate::work::{Act, End, What};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    HandedOut,
    Told,
    /// A helper is done, and its answer went to whoever had sent it.
    Returned,
    /// Wants an answer from the user.
    Asked,
    Broke,
    /// Its commits came into the branch of the one it works for.
    Merged,
    /// Nothing says how it went on.
    CutOff,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    /// The act in the record, if there is one.
    pub id: String,
    pub at: i64,
    pub kind: Kind,
    pub from: String,
    /// `None` if it is for the user, or for nobody.
    pub to: Option<String>,
    /// What was handed out. Empty for the others.
    pub title: String,
}

/// What somebody handed out, wrote and got back. Whoever is meant is only named
/// if the records make it clear.
pub fn passed(actor: &str, acts: &[Arc<Act>]) -> Vec<Event> {
    let mut found = Vec::new();
    for act in acts {
        let Some(at) = seconds(&act.from) else {
            continue;
        };
        let event = |at, kind, title: &str, from: &str, to: &str| Event {
            id: act.id.clone(),
            at,
            kind,
            from: from.to_owned(),
            to: Some(to.to_owned()),
            title: title.to_owned(),
        };
        match &act.what {
            What::Started {
                title,
                whom: Some(whom),
                helper,
            } => {
                found.push(event(at, Kind::HandedOut, title, actor, whom));
                let back = act.to.as_deref().and_then(seconds);
                if let Some(back) = back.filter(|_| *helper && act.end == End::Done) {
                    found.push(event(back, Kind::Returned, "", whom, actor));
                }
            }
            What::Told { whom: Some(whom) } if act.end != End::Failed => {
                found.push(event(at, Kind::Told, "", actor, whom));
            }
            _ => {}
        }
    }
    found
}

/// The turns for the worse, and the questions. `chief` is whom it works for.
pub fn turned(actor: &str, chief: Option<&str>, spells: &[Spell]) -> Vec<Event> {
    let turned = spells.iter().filter_map(|spell| {
        let (kind, to) = match (spell.state, &spell.doing) {
            (State::YourTurn, _) => (Kind::Asked, None),
            (State::Failed, _) => (Kind::Broke, chief),
            (State::Unclear, Doing::CutOff) => (Kind::CutOff, None),
            _ => return None,
        };
        Some(Event {
            id: format!("{actor}:{}", spell.from),
            at: spell.from,
            kind,
            from: actor.to_owned(),
            to: to.map(str::to_owned),
            title: String::new(),
        })
    });
    turned.collect()
}

pub fn merged(chief: &str, merges: Vec<Merge>) -> Vec<Event> {
    let merged = merges.into_iter().map(|merge| Event {
        id: format!("{}:{}", merge.commit, merge.whose),
        at: merge.at,
        kind: Kind::Merged,
        from: merge.whose,
        to: Some(chief.to_owned()),
        title: String::new(),
    });
    merged.collect()
}
