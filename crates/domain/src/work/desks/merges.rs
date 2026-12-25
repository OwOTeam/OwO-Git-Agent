//! When the commits of somebody came into the branch of somebody else, read
//! from what Git writes down about the branch. The commits are the same before
//! and after, so it does not matter how they were merged. Whoever rewrites
//! them, for example with a rebase, makes others of them.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::reflog::Step;
use crate::time::seconds;

/// Somebody's commits that arrived with one step of the branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    pub at: i64,
    pub whose: String,
    /// Where the branch pointed after it.
    pub commit: String,
}

/// `steps` with the latest first, as Git lists them. `parents` are those of all
/// commits since the earliest step. `made` says whose a commit is.
pub fn merges(
    steps: &[Step],
    parents: &HashMap<String, Vec<String>>,
    made: &BTreeMap<String, String>,
) -> Vec<Merge> {
    let mut known: BTreeSet<&str> = BTreeSet::new();
    let mut found = Vec::new();
    for (at, step) in steps.iter().rev().enumerate() {
        let mut arrived: BTreeSet<&String> = BTreeSet::new();
        let mut left = vec![&step.commit[..]];
        while let Some(commit) = left.pop() {
            let Some((commit, parents)) = parents.get_key_value(commit) else {
                continue;
            };
            if known.insert(commit) {
                arrived.extend(made.get(commit));
                left.extend(parents.iter().map(String::as_str));
            }
        }
        // The first step only says where the branch was before. A commit that
        // was made on the branch itself did not come from anywhere.
        if at == 0 || step.action == "commit" {
            continue;
        }
        let Some(time) = seconds(&step.date) else {
            continue;
        };
        found.extend(arrived.into_iter().map(|whose| Merge {
            at: time,
            whose: whose.clone(),
            commit: step.commit.clone(),
        }));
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
        let whose = [
            ("x", "dev"),
            ("y", "dev"),
            ("z", "test"),
            ("own", "lead"),
            ("b", "early"),
        ];
        let whose = whose.map(|(id, one)| (id.to_owned(), one.to_owned()));
        let steps = [
            step("own", 5, "commit"),
            step("z", 4, "merge"),
            step("m", 3, "merge"),
            step("b", 1, "commit"),
        ];
        let found = merges(&steps, &parents.into(), &whose.into());
        let found: Vec<_> = found
            .iter()
            .map(|one| (&one.whose[..], &one.commit[..]))
            .collect();
        assert_eq!(found, [("dev", "m"), ("test", "z")]);
    }
}
