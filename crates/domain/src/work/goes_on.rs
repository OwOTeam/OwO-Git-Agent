//! Whether two files hold one conversation. This is the only place that decides
//! it: for the desks and the maps ([`super::whole`]), and for the cards, the
//! trash and the words of a conversation ([`crate::board::kin`]).
//!
//! When Claude Code goes on with a conversation in a new file, it puts a summary
//! and a copy of the last messages in front, and never writes to the old one
//! again. A summary alone says nothing: most of them stay in the same file. The
//! sign is an answer that is in both, and that only one of them goes on from it.
//! If both do, they are two conversations. An error in place of an answer is no
//! such sign: two that nobody answered have nothing else in common. It only
//! counts together with the request before it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What a line of a file is, as far as it counts here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Asked,
    /// `done` is false for an error that stands in place of an answer.
    Answered {
        done: bool,
    },
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    /// The same in a copy. If it has none of its own, the time in its place.
    pub id: &'a str,
    pub at: &'a str,
    pub kind: Kind,
}

/// One file.
#[derive(Debug, Clone)]
pub struct Trail<'a> {
    /// Of its conversation.
    pub id: &'a str,
    pub began: &'a str,
    pub steps: Vec<Step<'a>>,
}

/// Two files that hold the same answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    /// The one that has more behind it: the source of the copy, or the first
    /// that went on if both are copies.
    pub source: usize,
    pub copy: usize,
    /// When the last thing happened that both have.
    pub last: String,
    /// When the copy went on from there.
    pub parted: Option<String>,
    /// Which one goes on. `None` if both do.
    newer: Option<usize>,
}

/// What two files have in common.
#[derive(Default)]
struct Shared<'a> {
    last: &'a str,
    request: bool,
    answer: bool,
    error: bool,
}

/// Which files belong together. Files are named by their places in the list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Family {
    pub pairs: Vec<Pair>,
    /// For each file, the newest one of its conversation.
    pub newest: Vec<usize>,
}

impl Family {
    pub fn of(trails: &[Trail]) -> Family {
        let pairs = pairs(trails);
        let next = next(&pairs, trails.len());
        let newest = (0..trails.len()).map(|at| last_of(&next, at)).collect();
        Family { pairs, newest }
    }

    /// Those that parted: both went on, or one is a copy of an older file of a
    /// conversation that goes on elsewhere.
    pub fn parted(&self) -> impl Iterator<Item = &Pair> {
        let is_other = |pair: &&Pair| self.newest[pair.source] != self.newest[pair.copy];
        self.pairs.iter().filter(is_other)
    }
}

fn pairs(trails: &[Trail]) -> Vec<Pair> {
    let mut holders: HashMap<&str, Vec<(usize, Step)>> = HashMap::new();
    for (at, trail) in trails.iter().enumerate() {
        // Without an id of its own, it has the time in its place.
        let own = trail.steps.iter().filter(|step| step.id != step.at);
        for step in own.filter(|step| step.kind != Kind::Other) {
            holders.entry(step.id).or_default().push((at, *step));
        }
    }
    let mut shared: BTreeMap<(usize, usize), Shared> = BTreeMap::new();
    for held in holders.values() {
        let who: BTreeSet<usize> = held.iter().map(|(at, _)| *at).collect();
        let latest = held.iter().map(|(_, step)| step.at).max();
        let is = |kind: Kind| held.iter().any(|(_, step)| step.kind == kind);
        for one in &who {
            for other in who.range(one + 1..) {
                let known = shared.entry((*one, *other)).or_default();
                known.last = known.last.max(latest.unwrap_or_default());
                known.request |= is(Kind::Asked);
                known.answer |= is(Kind::Answered { done: true });
                known.error |= is(Kind::Answered { done: false });
            }
        }
    }
    let is_sure = |both: &Shared| both.answer || (both.error && both.request);
    let shared = shared.into_iter().filter(|(_, both)| is_sure(both));
    shared
        .map(|((one, other), Shared { last, .. })| {
            let rank = |at: usize| (trails[at].began, trails[at].after(last), trails[at].id);
            let (source, copy) = match rank(one) <= rank(other) {
                true => (one, other),
                false => (other, one),
            };
            let goes_on = |one: usize, other: usize| goes_on(&trails[one], &trails[other], last);
            let newer = match (goes_on(source, copy), goes_on(copy, source)) {
                (true, true) => None,
                (true, false) => Some(source),
                _ => Some(copy),
            };
            Pair {
                source,
                copy,
                last: last.to_owned(),
                parted: trails[copy].after(last).map(str::to_owned),
                newer,
            }
        })
        .collect()
}

impl<'a> Trail<'a> {
    /// When something happened first after a moment.
    fn after(&self, last: &str) -> Option<&'a str> {
        let times = self.steps.iter().map(|step| step.at);
        times.filter(|at| *at > last).min()
    }
}

/// Whether somebody worked on in it. What the user types last into the old one,
/// such as the wish to go on elsewhere, gets no answer there.
fn goes_on(trail: &Trail, other: &Trail, last: &str) -> bool {
    let parted = other.after(last);
    let mut later = trail.steps.iter().filter(|step| step.at > last);
    later.any(|step| match step.kind {
        Kind::Answered { done } => done,
        Kind::Asked => parted.is_some_and(|parted| step.at > parted),
        Kind::Other => false,
    })
}

/// For each file the one that goes on from it. If several do, it belongs to
/// the first of them, and the others are forks.
fn next(pairs: &[Pair], count: usize) -> Vec<Option<usize>> {
    let mut next: Vec<Option<(bool, &str, usize)>> = vec![None; count];
    for pair in pairs {
        let Some(newer) = pair.newer else { continue };
        let (older, parted) = match newer == pair.copy {
            true => (pair.source, pair.parted.as_deref()),
            // A copy in which nothing happened yet.
            false => (pair.copy, None),
        };
        let found = (parted.is_none(), parted.unwrap_or_default(), newer);
        next[older] = Some(next[older].map_or(found, |known| known.min(found)));
    }
    let next = next.into_iter();
    next.map(|found| found.map(|(_, _, at)| at)).collect()
}

fn last_of(next: &[Option<usize>], from: usize) -> usize {
    let after = std::iter::successors(Some(from), |at| next[*at]);
    // Files that name each other in a circle are no reason to stop here.
    after.take(next.len() + 1).last().unwrap_or(from)
}
