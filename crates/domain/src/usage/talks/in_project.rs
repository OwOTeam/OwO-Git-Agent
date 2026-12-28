//! The answers of one project, whenever they were given.

use std::collections::BTreeSet;

use super::{Answers, Held, Known, above};
use crate::board::Agent;
use crate::usage::project::{Used, Whole};

/// Which conversations belong to the project, and what they are called.
pub struct Own<'a> {
    pub agent: Agent,
    /// Conversations of tasks of this program. The ledger has what they used.
    pub tasks: &'a BTreeSet<String>,
    pub is_own: &'a dyn Fn(&Held) -> bool,
    /// The conversation that a file belongs to. One can have several.
    pub talk_of: &'a dyn Fn(&str) -> String,
}

impl Answers {
    /// Adds the answers of the project, each of them once. Those of tasks are
    /// left to the ledger, and only say how much their conversation took.
    pub fn count_in(&self, own: &Own, whole: &mut Whole) {
        let ours = self.ours(own.agent, own.tasks);
        let is_own: Vec<bool> = self.held.iter().map(own.is_own).collect();
        let helps = self.helps();
        // What a helper used belongs to the conversation that sent it out.
        let talk = |held| {
            let first = above(held, &helps).last();
            first.map_or_else(String::new, |talk| (own.talk_of)(talk))
        };
        let talks: Vec<String> = self.held.iter().map(talk).collect();
        for Known {
            answer,
            first: (_, place),
            holders,
        } in self.known.values()
        {
            if !is_own[*place] {
                continue;
            }
            let held = &self.held[*place];
            let (tokens, would) = answer.measured(own.agent, held);
            let used = Used {
                at: answer.1,
                by: own.agent.into(),
                provider: None,
                model: &held.model,
                tokens: Some(tokens),
                would,
            };
            whole.see(own.agent, &talks[*place], &used, ours[*place]);
            if !holders.iter().any(|place| ours[*place]) {
                whole.add(&used);
            }
        }
    }
}
