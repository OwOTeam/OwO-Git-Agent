//! When the conversations were at work, when they paused, and since when two of
//! them got in each other's way. All times in here are seconds since 1970.

use std::sync::Arc;

use serde::Serialize;

use super::bonds::{Party, Reach};
use super::presence::STILL_GOING;
use super::{Act, End, What};
use crate::time::{rfc3339, seconds};

/// After so many seconds without a sign of life, it has paused.
const PAUSE: i64 = 600;

type Range = (i64, i64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Span {
    pub from: String,
    pub to: String,
}

/// One conversation in the course of time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub who: Party,
    pub busy: Vec<Span>,
    /// The parts of `busy` in which it was in the way of another one.
    pub clashes: Vec<Meeting>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Meeting {
    #[serde(flatten)]
    pub with: Party,
    pub times: Vec<Span>,
}

/// When something happened. Most acts are a moment. A command and a helper take
/// a while, and the conversation waits for them.
pub fn moments<'a>(acts: impl IntoIterator<Item = &'a Arc<Act>>, now: i64) -> Vec<Range> {
    let moment = |act: &Arc<Act>| {
        let from = seconds(&act.from)?;
        let to = match (&act.what, act.end) {
            // Nobody waits for one in the background.
            (What::Ran { background, .. }, _) if *background => from,
            (_, End::Running) => now,
            _ => act.to.as_deref().and_then(seconds).unwrap_or(from),
        };
        Some((from, to.max(from)))
    };
    acts.into_iter().filter_map(moment).collect()
}

/// The same conversations in the same order, with their times.
pub fn rows(reaches: &[Reach], now: i64) -> Vec<Row> {
    let busy: Vec<Vec<Range>> = reaches
        .iter()
        .map(|reach| joined(&reach.moments, PAUSE))
        .collect();
    // For so long after its last sign of life, a conversation still goes on.
    let awake = |reach: &Reach| {
        let ends = joined(&reach.moments, STILL_GOING);
        let ends = ends.into_iter();
        ends.map(|(from, to)| (from, (to + STILL_GOING).min(now.max(to))))
            .collect::<Vec<_>>()
    };
    let awake: Vec<Vec<Range>> = reaches.iter().map(awake).collect();

    let row = |(at, reach): (usize, &Reach)| {
        let meeting = |(place, other): (usize, &Reach)| {
            let since = if at == place {
                None
            } else {
                meet(reach, other)
            }?;
            let together = common(&awake[at], &awake[place]);
            let together = common(&together, &[(since, i64::MAX)]);
            let times = common(&busy[at], &together);
            (!times.is_empty()).then(|| Meeting {
                with: other.party(),
                times: written(&times),
            })
        };
        Row {
            who: reach.party(),
            busy: written(&busy[at]),
            clashes: reaches.iter().enumerate().filter_map(meeting).collect(),
        }
    };
    reaches.iter().enumerate().map(row).collect()
}

/// The moment from which both had changed the same file in the same folder, or
/// anything there while on the same branch.
fn meet(one: &Reach, other: &Reach) -> Option<i64> {
    let files = one.files.iter().filter_map(|(file, at)| {
        let others = other.files.get(file)?;
        Some(*at.max(others))
    });
    let is_together = one.branch().is_some() && one.branch() == other.branch();
    let folders = one.files.iter().filter(|_| is_together);
    let folders = folders.filter_map(|((folder, _), at)| {
        let others = other.files.iter();
        let others = others.filter(|((other, _), _)| other == folder);
        others.map(|(_, others)| *at.max(others)).min()
    });
    files.chain(folders).min()
}

/// Without the breaks that are no longer than `pause`.
fn joined(moments: &[Range], pause: i64) -> Vec<Range> {
    let mut moments = moments.to_vec();
    moments.sort_unstable();
    let mut found: Vec<Range> = Vec::new();
    for (from, to) in moments {
        match found.last_mut() {
            Some(last) if from - last.1 <= pause => last.1 = last.1.max(to),
            _ => found.push((from, to)),
        }
    }
    found
}

/// What lies in both. Each of them is sorted, and nothing in it overlaps.
fn common(one: &[Range], other: &[Range]) -> Vec<Range> {
    let mut found = Vec::new();
    let (mut a, mut b) = (0, 0);
    while let (Some(first), Some(second)) = (one.get(a), other.get(b)) {
        let (from, to) = (first.0.max(second.0), first.1.min(second.1));
        if from <= to {
            found.push((from, to));
        }
        if first.1 < second.1 {
            a += 1;
        } else {
            b += 1;
        }
    }
    found
}

fn written(ranges: &[Range]) -> Vec<Span> {
    let span = |(from, to): &Range| Span {
        from: rfc3339(*from),
        to: rfc3339(*to),
    };
    ranges.iter().map(span).collect()
}

#[cfg(test)]
mod tests {
    use super::super::category::Category;
    use super::super::tests::act;
    use super::*;
    use crate::board::Agent;

    /// Minutes, to be read more easily.
    fn reach(id: &str, branch: &str, moments: &[Range], files: &[(&str, i64)]) -> Reach {
        let file = |(name, at): &(&str, i64)| {
            let (folder, path) = name.split_once(':').unwrap();
            ((folder.to_owned(), path.to_owned()), at * 60)
        };
        Reach {
            agent: Agent::Claude,
            id: id.to_owned(),
            going: true,
            branch: Some(branch.to_owned()),
            files: files.iter().map(file).collect(),
            cards: Default::default(),
            moments: moments.iter().map(|(a, b)| (a * 60, b * 60)).collect(),
        }
    }

    fn minutes(spans: &[Span]) -> Vec<Range> {
        let minute = |text: &str| seconds(text).unwrap() / 60;
        let span = |span: &Span| (minute(&span.from), minute(&span.to));
        spans.iter().map(span).collect()
    }

    #[test]
    fn short_breaks_are_none() {
        let one = reach(
            "a",
            "x",
            &[(30, 30), (0, 0), (5, 12), (22, 22), (61, 61)],
            &[],
        );
        let rows = rows(&[one], 100 * 60);
        assert_eq!(minutes(&rows[0].busy), [(0, 30), (61, 61)]);
        assert_eq!(rows[0].clashes, []);
    }

    #[test]
    fn two_clash_from_the_moment_both_have_changed_a_file() {
        let one = reach("a", "x", &[(0, 40), (300, 310)], &[("/p:a.rs", 5)]);
        let other = reach("b", "y", &[(10, 60)], &[("/p:a.rs", 20), ("/p:b.rs", 10)]);
        let found = rows(&[one, other], 400 * 60);
        // Until one of them had been quiet for an hour. Later it is alone.
        assert_eq!(found[0].clashes[0].with.id, "b");
        assert_eq!(minutes(&found[0].clashes[0].times), [(20, 40)]);
        assert_eq!(minutes(&found[1].clashes[0].times), [(20, 60)]);

        // One after the other is no clash.
        let one = reach("a", "x", &[(0, 40)], &[("/p:a.rs", 5)]);
        let other = reach("b", "y", &[(101, 110)], &[("/p:a.rs", 105)]);
        assert!(
            rows(&[one, other], 400 * 60)
                .iter()
                .all(|row| row.clashes.is_empty())
        );
    }

    #[test]
    fn the_same_branch_only_matters_in_the_same_folder() {
        let one = reach("a", "x", &[(0, 40)], &[("/p:a.rs", 5)]);
        let near = reach("b", "x", &[(0, 40)], &[("/p:b.rs", 9)]);
        let found = rows(&[one.clone(), near], 60 * 60);
        assert_eq!(minutes(&found[0].clashes[0].times), [(9, 40)]);
        let far = reach("b", "x", &[(0, 40)], &[("/q:a.rs", 9)]);
        assert_eq!(rows(&[one, far], 60 * 60)[0].clashes, []);
    }

    #[test]
    fn a_command_takes_a_while_unless_nobody_waits_for_it() {
        let ran = |background| What::Ran {
            note: String::new(),
            background,
            category: Category::Test,
            waits: false,
            command: String::new(),
        };
        let at = "2026-12-25T10:00:00Z";
        let start = seconds(at).unwrap();
        let of = |background, end, to: Option<&str>| {
            let act = Act {
                end,
                to: to.map(str::to_owned),
                ..act("c", at, ran(background))
            };
            moments([&Arc::new(act)], start + 500)[0].1 - start
        };
        assert_eq!(of(false, End::Done, Some("2026-12-25T10:01:00Z")), 60);
        assert_eq!(of(false, End::Running, None), 500);
        assert_eq!(of(false, End::Unclear, None), 0);
        assert_eq!(of(true, End::Running, None), 0);
    }
}
