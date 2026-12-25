//! What agents do on this computer: who, when, what, how it ended, and what it
//! used. The view of conversations is only the first reader. Later ones, such
//! as the places of agents, use the same records, so nothing here is made for
//! one page.

pub mod commits;
pub mod links;
pub mod names;
pub mod places;
pub mod presence;
pub mod record;
pub mod scene;
pub mod spent;
pub mod totals;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::board::Agent;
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
    /// A command. Only what the agent says about it, because the command itself
    /// can hold secrets.
    Ran {
        note: String,
        background: bool,
    },
    Committed {
        commit: String,
    },
    /// Started a helper, or a conversation of its own.
    Started {
        title: String,
        whom: Option<String>,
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

/// Every act of an actor once, in the order of time. Nothing is said to run on
/// if the conversation it belongs to is over.
pub fn settle(acts: Vec<Act>, presence: Presence) -> Vec<Act> {
    let mut once: BTreeMap<String, Act> = BTreeMap::new();
    for act in acts {
        match once.get_mut(&act.id) {
            Some(known) => known.join(act),
            None => {
                once.insert(act.id.clone(), act);
            }
        }
    }
    let mut acts: Vec<Act> = once.into_values().collect();
    for act in &mut acts {
        if act.end == End::Running && !presence.lets_run(act.what.is_apart()) {
            act.end = End::Unclear;
        }
    }
    acts.sort_by(|a, b| (&a.from, &a.id).cmp(&(&b.from, &b.id)));
    acts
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

    fn ran(id: &str, background: bool) -> Act {
        let note = "Run the tests".to_owned();
        act(id, "2026-12-25T10:00:00Z", What::Ran { note, background })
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
            assert_eq!(settle(records, Presence::Busy), [ended.clone()]);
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
}
