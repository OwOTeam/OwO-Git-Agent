//! What stays of a command that has run: how long it took and how it ended.

use serde::{Deserialize, Serialize};

use super::{Bytes, COUNTED, Importance, Kind};

/// Within a day, the tools and the things a command loads are still the same.
const FRESH: i64 = 24 * 60 * 60;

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

impl End {
    /// From what a shell reports: 128 and the number of a signal. Hang up,
    /// interrupt, kill and terminate come from outside, for example when the
    /// memory is full. The others mean that the program has crashed.
    pub fn of(code: i32) -> Self {
        match code {
            0 => End::Passed,
            129 | 130 | 137 | 143 => End::Interrupted,
            _ => End::Failed,
        }
    }

    /// It would have ended otherwise at another time, with the same code.
    pub fn says_nothing(self) -> bool {
        matches!(self, End::NoSpace | End::TimedOut | End::Interrupted)
    }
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
    /// How much the space got less meanwhile. `None` if nobody could tell.
    #[serde(default)]
    pub wrote: Option<Bytes>,
    /// Stands for the commit and everything else that can change the result.
    /// `None` if there was something that was not committed.
    #[serde(default)]
    pub state: Option<String>,
}

/// Among the runs of one command, the last one in the same state: if that was
/// not long ago and it passed.
pub fn passed_before<'a>(
    runs: impl DoubleEndedIterator<Item = &'a Run>,
    state: &str,
    now: i64,
) -> Option<&'a Run> {
    let same = |run: &&Run| run.state.as_deref() == Some(state);
    let ran = |run: &&Run| matches!(run.end, End::Passed | End::Failed);
    let last = runs.rev().filter(same).find(ran)?;
    let ended = last.at + last.waited + last.took;
    (last.end == End::Passed && (0..FRESH).contains(&(now - ended))).then_some(last)
}

/// Whether to run it once more: it did not end because of the code, and it is
/// known to do no harm the second time.
pub fn worth_repeating(end: End, kind: Kind) -> bool {
    end.says_nothing() && kind != Kind::Other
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
