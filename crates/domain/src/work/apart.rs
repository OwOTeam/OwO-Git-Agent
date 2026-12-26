//! What goes on beside a conversation: commands in the background, and helpers.

use std::sync::Arc;

use serde::Serialize;

use super::category::Category;
use super::{Act, End, What};
use crate::time::seconds;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub running: usize,
    pub done: usize,
    pub failed: usize,
    pub stopped: usize,
    pub unclear: usize,
}

/// A command in the background.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Job {
    pub id: String,
    /// What the agent says about it. Empty if it says nothing.
    pub note: String,
    pub category: Category,
    /// It also waits, and nobody can say for how long.
    pub waits: bool,
    /// Without its secrets.
    pub command: String,
    pub from: String,
    pub to: Option<String>,
    pub end: End,
    /// `None` as long as it runs, and if nothing says when it ended.
    pub seconds: Option<i64>,
}

/// How long the commands of one category took, as far as their ends are known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Took {
    pub category: Category,
    /// So many commands, whatever became of them.
    pub count: usize,
    /// These are not over yet.
    pub running: usize,
    /// What ran at the same time counts once.
    pub seconds: i64,
    /// One after the other. The difference is what was saved.
    pub added: i64,
    pub waits: bool,
    /// So many began, and nothing says how they ended. They are not counted.
    pub unclear: usize,
}

pub fn tally<'a>(acts: impl IntoIterator<Item = &'a Arc<Act>>) -> Tally {
    let mut tally = Tally::default();
    for act in acts.into_iter().filter(|act| act.what.is_beside()) {
        *match act.end {
            End::Running => &mut tally.running,
            End::Done => &mut tally.done,
            End::Failed => &mut tally.failed,
            End::Stopped => &mut tally.stopped,
            End::Unclear => &mut tally.unclear,
        } += 1;
    }
    tally
}

/// The commands in the background. What still runs comes first, and then the
/// latest.
pub fn jobs<'a>(acts: impl IntoIterator<Item = &'a Arc<Act>>) -> Vec<Job> {
    let job = |act: &Arc<Act>| match &act.what {
        What::Ran {
            note,
            background: true,
            category,
            waits,
            command,
        } => Some(Job {
            id: act.id.clone(),
            note: note.clone(),
            category: *category,
            waits: *waits,
            command: command.clone(),
            from: act.from.clone(),
            to: act.to.clone(),
            end: act.end,
            seconds: span(&act.from, act.to.as_deref()).map(|(from, to)| to - from),
        }),
        _ => None,
    };
    let mut jobs: Vec<Job> = acts.into_iter().filter_map(job).collect();
    jobs.sort_by(|a, b| {
        let rests = |job: &Job| job.end != End::Running;
        (rests(a), &b.from, &b.id).cmp(&(rests(b), &a.from, &a.id))
    });
    jobs
}

fn span(from: &str, to: Option<&str>) -> Option<(i64, i64)> {
    let from = seconds(from)?;
    Some((from, seconds(to?)?.max(from)))
}

pub fn took(jobs: &[Job]) -> Vec<Took> {
    let mut categories: Vec<Category> = jobs.iter().map(|job| job.category).collect();
    categories.sort_unstable();
    categories.dedup();
    let of = |category: Category| {
        let own = || jobs.iter().filter(move |job| job.category == category);
        let mut spans: Vec<(i64, i64)> = own()
            .filter_map(|job| span(&job.from, job.to.as_deref()))
            .collect();
        let added = spans.iter().map(|(from, to)| to - from).sum();
        spans.sort_unstable();
        let (mut seconds, mut until) = (0, i64::MIN);
        for (from, to) in spans {
            seconds += (to - from.max(until)).max(0);
            until = until.max(to);
        }
        Took {
            category,
            count: own().count(),
            running: own().filter(|job| job.end == End::Running).count(),
            seconds,
            added,
            waits: own().any(|job| job.waits),
            unclear: own().filter(|job| job.end == End::Unclear).count(),
        }
    };
    categories.into_iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{act, started};
    use super::*;

    /// A command from one minute to another.
    fn ran(id: &str, command: &str, from: u8, to: Option<u8>) -> Act {
        let at = |minute: u8| format!("2026-12-25T10:{minute:02}:00Z");
        Act {
            to: to.map(at),
            end: to.map_or(End::Running, |_| End::Done),
            ..act(id, &at(from), What::ran("", command, true))
        }
    }

    fn minutes(spans: &[(u8, u8)]) -> (i64, i64) {
        let acts: Vec<Arc<Act>> = spans
            .iter()
            .enumerate()
            .map(|(id, (from, to))| ran(&id.to_string(), "cargo test", *from, Some(*to)))
            .map(Arc::new)
            .collect();
        let took = took(&jobs(&acts));
        (took[0].seconds / 60, took[0].added / 60)
    }

    #[test]
    fn what_ran_at_the_same_time_counts_once() {
        assert_eq!(minutes(&[(0, 10), (0, 10)]), (10, 20));
        assert_eq!(minutes(&[(0, 10), (10, 20)]), (20, 20));
        assert_eq!(minutes(&[(4, 14), (0, 10)]), (14, 20));
        // One inside of the other, and a break.
        assert_eq!(minutes(&[(0, 10), (2, 4), (30, 31)]), (11, 13));
    }

    #[test]
    fn what_did_not_end_is_not_added_up() {
        let lost = Act {
            end: End::Unclear,
            ..ran("2", "npm test", 1, None)
        };
        let acts = [
            ran("1", "flock a cargo test", 0, Some(2)),
            lost,
            ran("3", "cargo test", 3, None),
            ran("4", "sleep 60", 0, Some(1)),
        ]
        .map(Arc::new);
        let jobs = jobs(&acts);
        let ids: Vec<_> = jobs.iter().map(|job| &job.id[..]).collect();
        assert_eq!(ids, ["3", "2", "4", "1"]);
        let test = Took {
            category: Category::Test,
            count: 3,
            running: 1,
            seconds: 120,
            added: 120,
            waits: true,
            unclear: 1,
        };
        let wait = Took {
            category: Category::Wait,
            count: 1,
            running: 0,
            seconds: 60,
            added: 60,
            waits: false,
            unclear: 0,
        };
        assert_eq!(took(&jobs), [test, wait]);
    }

    #[test]
    fn counts_only_what_is_beside_the_conversation() {
        let at = "2026-12-25T10:00:00Z";
        let started = |helper| act("h", at, started(None, helper));
        let front = act("f", at, What::ran("Test", "cargo test", false));
        let acts = [
            started(true),
            started(false),
            front,
            ran("1", "make", 0, Some(1)),
        ]
        .map(Arc::new);
        let expected = Tally {
            running: 1,
            done: 1,
            ..Tally::default()
        };
        assert_eq!(tally(&acts), expected);
    }
}
