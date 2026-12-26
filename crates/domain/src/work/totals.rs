//! What came of a conversation, added up from its acts.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Serialize;

use super::plan::Plan;
use super::record::{Closing, Ending};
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
pub fn totals(agent: Agent, acts: &[Arc<Act>], endings: &[Ending]) -> Totals {
    let mut found = Totals {
        steps: steps(acts, endings),
        ..Totals::default()
    };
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
        // Codex also reports how full a conversation is. That is not an answer.
        if spent.is_nothing() {
            continue;
        }
        match spent.cost(agent, model, seconds(at).unwrap_or(0)) {
            Some(cost) => *found.cost.get_or_insert_default() += cost,
            None => found.unpriced += 1,
        }
    }
    found
}

/// The list as it stands. Whatever the agent does later without a new one, this
/// one ended with its last words.
fn steps(acts: &[Arc<Act>], endings: &[Ending]) -> Option<(usize, usize)> {
    let mut lists = acts.iter().rev();
    let (at, plan) = lists.find_map(|act| Some((&act.from, Plan::of(&act.what)?)))?;
    let mut later = endings.iter().rev().take_while(|ending| ending.at >= *at);
    let has_said = later.any(|ending| matches!(ending.how, Closing::Said { .. }));
    let plan = if has_said { plan.at_rest() } else { plan };
    Some((plan.done, plan.all))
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
        ]
        .map(Arc::new);
        let found = totals(Agent::Claude, &acts, &[]);
        assert_eq!(found.files.len(), 1);
        assert_eq!(found.commits, ["1a2b3c4"]);
        assert_eq!(found.steps, Some((2, 3)));
        assert_eq!((found.spent, found.cost, found.unpriced), (None, None, 0));
    }

    #[test]
    fn the_last_step_ends_with_the_answer() {
        let step = Some("Test".to_owned());
        let what = What::Planned {
            done: 2,
            all: 3,
            step,
        };
        let acts = [act("p", "3", what), act("q", "7", What::Asked { by: None })];
        let acts = acts.map(Arc::new);
        let steps = |at: &str, how| {
            let at = at.to_owned();
            totals(Agent::Claude, &acts, &[Ending { at, how }]).steps
        };
        let said = || Closing::Said { question: None };
        assert_eq!(steps("5", said()), Some((3, 3)));
        assert_eq!(steps("5", Closing::Stopped), Some((2, 3)));
        // It ended before this list was made.
        assert_eq!(steps("1", said()), Some((2, 3)));
    }

    #[test]
    fn without_a_price_the_amount_is_unknown_and_not_nothing() {
        let told = |unpriced: [bool; 2]| {
            let answers = unpriced.map(|unpriced| {
                let mut act = answer(&format!("{unpriced}"), "gpt-5.5", 1000);
                act.spent.as_mut().unwrap().unpriced = unpriced;
                Arc::new(act)
            });
            let mut full = answer("full", "gpt-5.5", 0);
            full.spent.as_mut().unwrap().unpriced = true;
            let [one, other] = answers;
            let acts = [one, other, Arc::new(full)];
            let found = totals(Agent::Codex, &acts, &[]);
            (found.cost, found.unpriced)
        };
        // The same id twice is the same answer.
        assert_eq!(told([true, true]), (None, 1));
        assert_eq!(told([false, true]), (Some(30_000_000), 1));
        assert_eq!(told([false, false]), (Some(30_000_000), 0));
    }

    #[test]
    fn an_answer_in_two_copies_was_paid_once() {
        let acts = [
            answer("m1", "claude-opus-5-6", 1000),
            answer("m1", "claude-opus-5-6", 1000),
            answer("m2", "claude-new", 10),
        ]
        .map(Arc::new);
        let found = totals(Agent::Claude, &acts, &[]);
        assert_eq!(found.spent.map(|spent| spent.output), Some(1010));
        assert_eq!((found.cost, found.unpriced), (Some(20_000_000), 1));
    }
}
