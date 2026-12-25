//! When the commits of somebody came into a branch that work is merged into,
//! read from what Git writes down about the branch. The commits are the same
//! before and after, so it does not matter how they were merged. Whoever
//! rewrites them, for example with a rebase, makes others of them.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::reflog::Step;
use crate::time::seconds;

/// Who made a commit, and on which branch, as far as Git said so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub whose: String,
    pub on: Option<String>,
}

/// From and until, in seconds since 1970.
pub type Span = (i64, i64);

/// A branch that work is merged into.
#[derive(Debug, Clone, Default)]
pub struct Target {
    pub branch: String,
    /// What happened to it, the latest first, with the one before.
    pub steps: Vec<Step>,
    /// Of all commits since the earliest step.
    pub parents: HashMap<String, Vec<String>>,
    /// Commits that it has had for longer.
    pub before: BTreeSet<String>,
    /// When those ran something who work on this branch and do not lead.
    pub others: Vec<Span>,
}

/// Somebody's commits that arrived with one step of a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    pub at: i64,
    pub whose: String,
    /// Where the branch pointed after it.
    pub commit: String,
}

/// Every commit arrives once: where it was seen first. What follows only
/// brings another branch up to date. `lead` is when the one who leads ran
/// something: if another one did, who works on the branch, they caught up with
/// the others, and nothing was handed in.
pub fn merges(targets: &[Target], made: &BTreeMap<String, Made>, lead: &[Span]) -> Vec<Merge> {
    let ran = |spans: &[Span], at: i64| spans.iter().any(|(from, to)| (*from..=*to).contains(&at));
    let mut first: BTreeMap<&str, (i64, usize, &str)> = BTreeMap::new();
    for (place, target) in targets.iter().enumerate() {
        for (commit, step) in arrivals(target) {
            let is_own = |made: &Made| made.on.as_ref() == Some(&target.branch);
            let Some(at) = seconds(&step.date) else {
                continue;
            };
            let catches_up = ran(&target.others, at) && !ran(lead, at);
            if catches_up || made.get(commit).is_none_or(is_own) {
                continue;
            }
            let found = (at, place, &step.commit[..]);
            let known = first.entry(commit).or_insert(found);
            *known = found.min(*known);
        }
    }
    let arrived = first.into_iter().filter_map(|(commit, (at, place, step))| {
        let made = made.get(commit)?;
        let is_older = |target: &Target| {
            target.before.contains(commit) && made.on.as_ref() != Some(&target.branch)
        };
        let is_new = !targets.iter().any(is_older);
        is_new.then_some((at, place, step, &made.whose))
    });
    // Several commits of one of them come with one merge.
    let arrived: BTreeSet<_> = arrived.collect();
    let merge = |(at, _, commit, whose): (i64, usize, &str, &String)| Merge {
        at,
        whose: whose.clone(),
        commit: commit.to_owned(),
    };
    arrived.into_iter().map(merge).collect()
}

/// The commits that a branch got from elsewhere, each with the step that
/// brought it.
fn arrivals(target: &Target) -> Vec<(&str, &Step)> {
    let mut known: BTreeSet<&str> = BTreeSet::new();
    let mut found = Vec::new();
    for (at, step) in target.steps.iter().rev().enumerate() {
        // The first step only says where the branch was before. A commit that
        // was made on the branch itself did not come from anywhere, unless it
        // ends a merge.
        let parents = target.parents.get(&step.commit).map_or(0, Vec::len);
        let is_new = at > 0 && (step.action != "commit" || parents > 1);
        let mut left = vec![&step.commit[..]];
        while let Some(commit) = left.pop() {
            let Some((commit, parents)) = target.parents.get_key_value(commit) else {
                continue;
            };
            if known.insert(commit) {
                left.extend(parents.iter().map(String::as_str));
                if is_new {
                    found.push((&commit[..], step));
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(commit: &str, second: u32, action: &str) -> Step {
        Step {
            commit: commit.to_owned(),
            date: format!("2026-12-25T10:00:{second:02}Z"),
            action: action.to_owned(),
            detail: String::new(),
            subject: String::new(),
        }
    }

    #[test]
    fn a_merge_is_when_the_commits_arrive() {
        // a - b - m, with x and y beside it, and then z on top of m.
        let parents = [
            ("b", vec!["a"]),
            ("x", vec!["a"]),
            ("y", vec!["x"]),
            ("m", vec!["b", "y"]),
            ("z", vec!["m"]),
            ("own", vec!["z"]),
        ];
        let owned = |list: Vec<&str>| list.into_iter().map(str::to_owned).collect();
        let parents = parents.map(|(id, list)| (id.to_owned(), owned(list)));
        let made = |id: &str, whose: &str| {
            let whose = whose.to_owned();
            (id.to_owned(), Made { whose, on: None })
        };
        let made = BTreeMap::from([
            made("x", "dev"),
            made("y", "dev"),
            made("z", "test"),
            made("own", "lead"),
            made("b", "early"),
        ]);
        let next = Target {
            branch: "next".to_owned(),
            steps: vec![
                step("own", 5, "commit"),
                step("z", 4, "merge"),
                // The end of a merge with a conflict.
                step("m", 3, "commit"),
                step("b", 1, "commit"),
            ],
            parents: parents.into(),
            ..Target::default()
        };
        let mut main = Target {
            branch: "main".to_owned(),
            steps: vec![step("z", 9, "merge"), step("a", 0, "commit")],
            ..next.clone()
        };
        let found = |targets: &[Target], lead: &[Span]| {
            let found = merges(targets, &made, lead).into_iter();
            let found = found.map(|one| format!("{} {}", one.whose, one.commit));
            found.collect::<Vec<_>>().join(", ")
        };
        assert_eq!(found(std::slice::from_ref(&next), &[]), "dev m, test z");
        // `b` was made on `next` directly, and nobody could say so.
        let both = "dev m, test z, early z";
        assert_eq!(found(&[main.clone(), next.clone()], &[]), both);
        // Somebody who works on `main` catches up, unless the lead did it.
        let at = seconds("2026-12-25T10:00:09Z").unwrap();
        main.others = vec![(at, at)];
        assert_eq!(found(&[main.clone(), next.clone()], &[]), "dev m, test z");
        assert_eq!(
            found(&[main.clone()], &[(at, at)]),
            "dev z, early z, test z"
        );
        // It was there yesterday already.
        main.before = BTreeSet::from(["x".to_owned(), "y".to_owned()]);
        assert_eq!(found(&[main, next], &[]), "test z");
    }
}
