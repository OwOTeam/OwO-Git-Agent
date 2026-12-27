//! What agents do on this computer: who, when, what, how it ended, and what it
//! used. The view of conversations is only the first reader. Later ones, such
//! as the places of agents, use the same records, so nothing here is made for
//! one page.

pub mod apart;
pub mod bonds;
pub mod category;
pub mod changes;
pub mod commits;
pub mod desks;
pub mod goes_on;
pub mod line;
pub mod links;
pub mod names;
pub mod places;
mod plan;
pub mod presence;
mod programs;
pub mod quotes;
pub mod record;
pub mod scene;
pub mod spent;
pub mod times;
pub mod totals;
pub mod whole;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::Serialize;

use crate::board::Agent;
use crate::time::{rfc3339, seconds};
use category::{Category, categorize};
use links::Parent;
use presence::Presence;
use spent::Spent;

/// A conversation, or a helper that one of them started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Actor {
    pub agent: Agent,
    pub id: String,
    pub title: String,
    /// `None` if nobody can say. It is not guessed.
    pub model: Option<String>,
    pub folder: String,
    pub branch: Option<String>,
    pub parent: Option<Parent>,
    pub presence: Presence,
    pub began_at: String,
    pub active_at: String,
}

impl Actor {
    pub fn helper_parent(&self) -> Option<&str> {
        let parent = self.parent.as_ref()?;
        (parent.how == links::How::Helper).then_some(parent.actor.as_str())
    }
}

/// One thing an actor did. Times are RFC 3339 in UTC, so they can be compared
/// as text.
///
/// A week can have more than a hundred thousand of them, and they are asked for
/// every few seconds. So everybody shares the ones that were read, as `Arc<Act>`, and only
/// one that has to say something else is copied (ADR-0070).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Act {
    /// From the record. The same act can stand there several times, and once
    /// more in every copy of the conversation.
    pub id: String,
    pub actor: Arc<str>,
    pub from: String,
    /// `None` if the record does not say when it ended.
    pub to: Option<String>,
    #[serde(flatten)]
    pub what: What,
    pub end: End,
    /// Only answers of a model use something.
    pub spent: Option<Spent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    /// The user wants something, or the conversation in `by` does.
    Asked {
        by: Option<String>,
    },
    Answered {
        model: String,
    },
    Edited {
        /// The work tree. `None` for a file outside the project.
        folder: Option<String>,
        /// Inside of it, with `/` on every system.
        path: String,
    },
    /// A command, and what the agent says about it.
    Ran {
        note: String,
        background: bool,
        category: Category,
        /// It also waits for something, such as its turn.
        waits: bool,
        /// Without its secrets, and only shown when somebody asks for it.
        #[serde(skip)]
        command: String,
    },
    Committed {
        commit: String,
        /// `None` if no branch was checked out.
        branch: Option<String>,
    },
    /// Started a helper, or a conversation of its own.
    Started {
        title: String,
        whom: Option<String>,
        helper: bool,
    },
    /// Wrote to another conversation. `None` if it is not clear to which.
    Told {
        whom: Option<String>,
    },
    /// A tool of an MCP server.
    Called {
        server: String,
        tool: String,
    },
    Loaded {
        skill: String,
    },
    /// The task list of the agent, as it stands now.
    Planned {
        done: usize,
        all: usize,
        /// The step that is worked on.
        step: Option<String>,
    },
    /// Wants an answer from the user before it goes on.
    Questioned {
        /// Short and without secrets. Empty if it wants its plan to be read.
        #[serde(skip)]
        text: String,
    },
    Other {
        name: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Running,
    Done,
    Failed,
    Stopped,
    /// It began, and nothing says how it ended.
    Unclear,
}

impl What {
    pub fn ran(note: &str, command: &str, background: bool) -> What {
        let (category, waits) = categorize(command);
        What::Ran {
            note: note.to_owned(),
            background,
            category,
            waits,
            command: line::shown(command),
        }
    }

    /// The conversation or helper that it is about, as far as it is known.
    pub(super) fn whom(&self) -> Option<&str> {
        match self {
            What::Asked { by: whom } | What::Told { whom } | What::Started { whom, .. } => {
                whom.as_deref()
            }
            _ => None,
        }
    }

    pub(super) fn whom_mut(&mut self) -> Option<&mut Option<String>> {
        match self {
            What::Asked { by: whom } | What::Told { whom } | What::Started { whom, .. } => {
                Some(whom)
            }
            _ => None,
        }
    }

    /// Belongs to the conversation, but goes on beside it. Another conversation
    /// belongs to itself.
    pub(crate) fn is_beside(&self) -> bool {
        self.is_apart() && !matches!(self, What::Started { helper: false, .. })
    }

    /// Goes on while the agent already talks about something else.
    fn is_apart(&self) -> bool {
        matches!(
            self,
            What::Ran {
                background: true,
                ..
            } | What::Started { .. }
        )
    }
}

/// Those with the same id as one. Hardly any is there twice, so the ids are only
/// looked at and not copied: a week has tens of thousands of acts.
fn once(acts: Vec<Arc<Act>>) -> Vec<Arc<Act>> {
    let mut places: HashMap<&str, usize> = HashMap::with_capacity(acts.len());
    let place_of = |act| {
        let next = places.len();
        *places.entry(act).or_insert(next)
    };
    let wanted: Vec<usize> = acts.iter().map(|act| &act.id[..]).map(place_of).collect();
    let mut once: Vec<Arc<Act>> = Vec::with_capacity(acts.len());
    for (act, place) in acts.into_iter().zip(wanted) {
        match once.get_mut(place) {
            Some(known) => {
                if let Some(joined) = known.joined(&act) {
                    *known = Arc::new(joined);
                }
            }
            None => once.push(act),
        }
    }
    once
}

/// Every act of an actor once, in the order of time. Nothing is said to run on
/// if the conversation it belongs to is over. `keeps_question` leaves a question
/// open all the same.
pub fn settle(acts: Vec<Arc<Act>>, presence: Presence, keeps_question: bool) -> Vec<Arc<Act>> {
    let mut acts = once(acts);
    for act in &mut acts {
        // Nothing runs while it waits for an answer, but it still waits.
        let asks = matches!(act.what, What::Questioned { .. });
        let goes_on = presence.lets_run(act.what.is_apart() || asks) || (asks && keeps_question);
        if act.end == End::Running && !goes_on {
            Arc::make_mut(act).end = End::Unclear;
        }
    }
    acts.sort_by(|a, b| (&a.from, &a.id).cmp(&(&b.from, &b.id)));
    acts
}

/// Ends what cannot run any more although nobody wrote it down: a watch whose
/// time is over, and what began before the agent was started again.
pub fn end_lost(
    acts: &mut [Arc<Act>],
    since: Option<i64>,
    limits: &BTreeMap<String, i64>,
    now: i64,
) {
    for act in acts.iter_mut().filter(|act| act.end == End::Running) {
        let Some(from) = seconds(&act.from) else {
            continue;
        };
        let limit = limits.get(&act.id).map(|limit| from + limit);
        let limit = limit.filter(|limit| *limit < now);
        let since = since.filter(|since| from < *since);
        let (end, at) = match (limit, since) {
            (Some(limit), since) if since.is_none_or(|since| limit <= since) => (End::Done, limit),
            (_, Some(since)) => (End::Unclear, since),
            _ => continue,
        };
        let act = Arc::make_mut(act);
        (act.end, act.to) = (end, Some(rfc3339(at)));
    }
}

impl Act {
    /// With what a second record of the same act knows. `None` if that is
    /// nothing new, as for nearly all acts of a conversation that was continued.
    fn joined(&self, other: &Act) -> Option<Act> {
        let from = (&self.from).min(&other.from);
        // `None` is less than any time.
        let to = (&self.to).max(&other.to);
        let end = match self.end {
            End::Running => other.end,
            known => known,
        };
        let spent = match (self.spent, other.spent) {
            (Some(own), Some(more)) => Some(own.max(&more)),
            (own, more) => own.or(more),
        };
        let is_known =
            *from == self.from && *to == self.to && end == self.end && spent == self.spent;
        (!is_known).then(|| Act {
            from: from.clone(),
            to: to.clone(),
            end,
            spent,
            ..self.clone()
        })
    }
}

#[cfg(test)]
pub(crate) mod tests;
