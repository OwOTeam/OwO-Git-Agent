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

/// One thing an actor did. Times are RFC 3339 in UTC, so they can be compared
/// as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Act {
    /// From the record. The same act can stand there several times, and once
    /// more in every copy of the conversation.
    pub id: String,
    pub actor: String,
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
fn once(acts: Vec<Act>) -> Vec<Act> {
    let mut places: HashMap<&str, usize> = HashMap::with_capacity(acts.len());
    let place_of = |act| {
        let next = places.len();
        *places.entry(act).or_insert(next)
    };
    let wanted: Vec<usize> = acts.iter().map(|act| &act.id[..]).map(place_of).collect();
    let mut once: Vec<Act> = Vec::with_capacity(acts.len());
    for (act, place) in acts.into_iter().zip(wanted) {
        match once.get_mut(place) {
            Some(known) => known.join(act),
            None => once.push(act),
        }
    }
    once
}

/// Every act of an actor once, in the order of time. Nothing is said to run on
/// if the conversation it belongs to is over.
pub fn settle(acts: Vec<Act>, presence: Presence) -> Vec<Act> {
    let mut acts = once(acts);
    for act in &mut acts {
        // Nothing runs while it waits for an answer, but it still waits.
        let goes_on = act.what.is_apart() || matches!(act.what, What::Questioned { .. });
        if act.end == End::Running && !presence.lets_run(goes_on) {
            act.end = End::Unclear;
        }
    }
    acts.sort_by(|a, b| (&a.from, &a.id).cmp(&(&b.from, &b.id)));
    acts
}

/// Ends what cannot run any more although nobody wrote it down: a watch whose
/// time is over, and what began before the agent was started again.
pub fn end_lost(acts: &mut [Act], since: Option<i64>, limits: &BTreeMap<String, i64>, now: i64) {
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
        (act.end, act.to) = (end, Some(rfc3339(at)));
    }
}

impl Act {
    /// Takes over what a second record of the same act knows.
    fn join(&mut self, other: Act) {
        if other.from < self.from {
            self.from = other.from;
        }
        // `None` is less than any time.
        self.to = self.to.take().max(other.to);
        if self.end == End::Running {
            self.end = other.end;
        }
        self.spent = match (self.spent, other.spent) {
            (Some(own), Some(more)) => Some(own.max(&more)),
            (own, more) => own.or(more),
        };
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn act(id: &str, from: &str, what: What) -> Act {
        Act {
            id: id.to_owned(),
            actor: "a".to_owned(),
            from: from.to_owned(),
            to: None,
            what,
            end: End::Running,
            spent: None,
        }
    }

    pub fn started(whom: Option<&str>, helper: bool) -> What {
        What::Started {
            title: "Sort".to_owned(),
            whom: whom.map(str::to_owned),
            helper,
        }
    }

    fn ran(id: &str, background: bool) -> Act {
        let what = What::ran("Run the tests", "cargo test", background);
        act(id, "2026-12-25T10:00:00Z", what)
    }

    #[test]
    fn one_act_in_several_records_counts_once() {
        let begun = ran("1", false);
        let ended = Act {
            to: Some("2026-12-25T10:05:00Z".to_owned()),
            end: End::Failed,
            ..begun.clone()
        };
        for records in [
            vec![begun.clone(), ended.clone(), begun.clone()],
            vec![ended.clone(), begun],
        ] {
            assert_eq!(
                settle(records, Presence::Busy),
                std::slice::from_ref(&ended)
            );
        }
    }

    #[test]
    fn nothing_runs_on_in_a_conversation_that_is_over() {
        let ends = |presence| {
            let acts = settle(vec![ran("1", false), ran("2", true)], presence);
            acts.iter().map(|act| act.end).collect::<Vec<_>>()
        };
        assert_eq!(ends(Presence::Busy), [End::Running, End::Running]);
        // It waits for the user, so only what stands apart can still run.
        assert_eq!(ends(Presence::Idle), [End::Unclear, End::Running]);
        assert_eq!(ends(Presence::Quiet), [End::Unclear, End::Unclear]);
    }

    #[test]
    fn nothing_outlives_its_limit_or_the_program_that_ran_it() {
        let began = seconds("2026-12-25T10:00:00Z").unwrap();
        let lost = |since: Option<i64>, limit: Option<i64>, now: i64| {
            let mut acts = [ran("1", true)];
            let limits = limit.map(|limit| ("1".to_owned(), limit));
            end_lost(
                &mut acts,
                since.map(|at| began + at),
                &limits.into_iter().collect(),
                began + now,
            );
            let [act] = acts;
            (act.end, act.to)
        };
        let at = |text: &str| Some(format!("2026-12-25T10:{text}Z"));
        assert_eq!(lost(None, None, 90_000), (End::Running, None));
        // A watch for half an hour.
        assert_eq!(lost(None, Some(1800), 1800), (End::Running, None));
        assert_eq!(lost(None, Some(1800), 1801), (End::Done, at("30:00")));
        // The agent was started again after ten minutes, or before all that.
        assert_eq!(lost(Some(600), None, 700), (End::Unclear, at("10:00")));
        assert_eq!(lost(Some(-600), None, 700), (End::Running, None));
        let both = lost(Some(600), Some(1800), 9000);
        assert_eq!(both, (End::Unclear, at("10:00")));
        let both = lost(Some(2400), Some(1800), 9000);
        assert_eq!(both, (End::Done, at("30:00")));
    }
}
