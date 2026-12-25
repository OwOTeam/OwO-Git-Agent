//! What stays of a command that has run: how long it took and how it ended.

use serde::{Deserialize, Serialize};

use super::Importance;

/// So many of the last runs count. Older ones say little: the project has
/// grown since, or the computer is another one.
const COUNTED: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Passed,
    /// The command itself says so.
    Failed,
    /// There was no space left for its files.
    NoSpace,
    TimedOut,
    /// The system ended it, or the computer went off.
    Interrupted,
    /// Somebody did not want it any more.
    Cancelled,
}

/// A line in the journal. The command itself is not in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// When it was asked for, in seconds since 1970.
    pub at: i64,
    pub digest: String,
    pub importance: Importance,
    /// Seconds.
    pub waited: i64,
    pub took: i64,
    pub end: End,
}

/// How long the same command will take, from its earlier runs, oldest first.
///
/// One that failed has often stopped early, so it only counts if none has
/// passed. Then the longest is taken, to be on the safe side.
pub fn expected<'a>(runs: impl DoubleEndedIterator<Item = &'a Run> + Clone) -> Option<i64> {
    let last = |end: End| {
        let runs = runs.clone().rev().filter(move |run| run.end == end);
        runs.take(COUNTED).map(|run| run.took).collect::<Vec<_>>()
    };
    let mut passed = last(End::Passed);
    if passed.is_empty() {
        return last(End::Failed).into_iter().max();
    }
    passed.sort_unstable();
    Some(passed[passed.len() / 2])
}
