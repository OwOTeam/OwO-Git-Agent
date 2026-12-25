//! What came of a conversation, added up from its acts.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::spent::Spent;
use super::{Act, End, What};
use crate::board::Agent;
use crate::time::seconds;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    /// Of the project. An edit that failed changed nothing.
    pub files: BTreeSet<String>,
    /// In the order in which they were made.
    pub commits: Vec<String>,
    /// Steps of the task list that are done, and all of them.
    pub steps: Option<(usize, usize)>,
    /// `None` if no answer says what it used. That is unknown and not zero.
    pub spent: Option<Spent>,
    /// Billionths of a dollar at published prices, for all answers with a price.
    pub cost: Option<u64>,
    /// Answers whose price is not known. They are missing in `cost`.
    pub unpriced: usize,
}

/// `acts` in the order of time. An answer that stands in several conversations,
/// because one is a copy of the other, was paid once.
pub fn totals<'a>(agent: Agent, acts: impl IntoIterator<Item = &'a Act>) -> Totals {
    let mut found = Totals::default();
    let mut answers: BTreeMap<&str, (&Spent, &str, &str)> = BTreeMap::new();
    for act in acts {
        match &act.what {
            What::Edited {
                folder: Some(_),
                path,
            } if !matches!(act.end, End::Failed | End::Stopped) => {
                found.files.insert(path.clone());
            }
            What::Committed { commit, .. } if !found.commits.contains(commit) => {
                found.commits.push(commit.clone());
            }
            What::Planned { done, all, .. } => found.steps = Some((*done, *all)),
            What::Answered { model } => {
                if let Some(spent) = &act.spent {
                    answers.insert(&act.id, (spent, model, &act.from));
                }
            }
            _ => {}
        }
    }
    for (spent, model, at) in answers.into_values() {
        found.spent.get_or_insert_default().add(spent);
        match spent.cost(agent, model, seconds(at).unwrap_or(0)) {
            Some(cost) => *found.cost.get_or_insert_default() += cost,
            None => found.unpriced += 1,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::tests::act;
    use super::*;

    fn answer(id: &str, model: &str, output: u64) -> Act {
        let model = model.to_owned();
        Act {
            spent: Some(Spent {
                output,
                ..Spent::default()
            }),
            ..act(id, "2026-12-25T10:00:00Z", What::Answered { model })
        }
    }

    #[test]
    fn adds_up_what_came_of_it() {
        let edit = |id, folder: Option<&str>, path: &str| {
            let folder = folder.map(str::to_owned);
            let path = path.to_owned();
            act(id, "1", What::Edited { folder, path })
        };
        let failed = Act {
            end: End::Failed,
            ..edit("5", Some("/p"), "b.rs")
        };
        let commit = |id| {
            act(
                id,
                "2",
                What::Committed {
                    commit: "1a2b3c4".to_owned(),
                    branch: None,
                },
            )
        };
        let plan = |done| {
            act(
                "p",
                "3",
                What::Planned {
                    done,
                    all: 3,
                    step: None,
                },
            )
        };
        let acts = [
            edit("1", Some("/p"), "a.rs"),
            edit("2", Some("/p"), "a.rs"),
            // Notes in another place are no files of the project.
            edit("6", None, "/tmp/notes"),
            failed,
            commit("3"),
            commit("4"),
            plan(1),
            plan(2),
        ];
        let found = totals(Agent::Claude, &acts);
        assert_eq!(found.files.len(), 1);
        assert_eq!(found.commits, ["1a2b3c4"]);
        assert_eq!(found.steps, Some((2, 3)));
        assert_eq!((found.spent, found.cost, found.unpriced), (None, None, 0));
    }

    #[test]
    fn an_answer_in_two_copies_was_paid_once() {
        let acts = [
            answer("m1", "claude-opus-5-6", 1000),
            answer("m1", "claude-opus-5-6", 1000),
            answer("m2", "claude-new", 10),
        ];
        let found = totals(Agent::Claude, &acts);
        assert_eq!(found.spent.map(|spent| spent.output), Some(1010));
        assert_eq!((found.cost, found.unpriced), (Some(20_000_000), 1));
    }
}
