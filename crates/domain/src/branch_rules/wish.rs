//! What somebody can ask of a ruleset in this program, and what has to be said
//! before it counts for everybody.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Demand;

/// GitHub refuses more.
pub const MOST_APPROVALS: u64 = 10;

/// The rules that can be changed here. All others are only shown and stay as
/// they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wish {
    pub no_force_push: bool,
    pub no_deletion: bool,
    pub pull_request: bool,
    /// People who have to agree. Only with a pull request, like the next one.
    pub approvals: u64,
    /// Everything that was discussed has to be settled.
    pub conversations: bool,
    /// Names of checks that have to pass.
    pub checks: BTreeSet<String>,
    pub signatures: bool,
    pub no_merge_commits: bool,
}

impl Wish {
    /// Protects against a slip and changes nothing about the daily work.
    pub fn recommended() -> Self {
        Wish {
            no_force_push: true,
            no_deletion: true,
            ..Wish::default()
        }
    }

    pub fn of<'a>(demands: impl IntoIterator<Item = &'a Demand>) -> Self {
        let mut wish = Wish::default();
        for demand in demands {
            match demand {
                Demand::NoForcePush => wish.no_force_push = true,
                Demand::NoDeletion => wish.no_deletion = true,
                Demand::Signatures => wish.signatures = true,
                Demand::NoMergeCommits => wish.no_merge_commits = true,
                Demand::Conversations => wish.conversations = true,
                Demand::PullRequest(asked) => {
                    wish.pull_request = true;
                    wish.approvals = wish.approvals.max(asked.approvals);
                }
                Demand::Checks { names, .. } => wish.checks.extend(names.iter().cloned()),
                _ => {}
            }
        }
        wish
    }

    /// Several rulesets count at once, and the strictest one wins.
    pub fn and(&self, other: &Wish) -> Wish {
        Wish {
            no_force_push: self.no_force_push || other.no_force_push,
            no_deletion: self.no_deletion || other.no_deletion,
            pull_request: self.pull_request || other.pull_request,
            approvals: self.approvals.max(other.approvals),
            conversations: self.conversations || other.conversations,
            checks: self.checks.union(&other.checks).cloned().collect(),
            signatures: self.signatures || other.signatures,
            no_merge_commits: self.no_merge_commits || other.no_merge_commits,
        }
    }

    /// Without a pull request, nobody can approve or discuss anything.
    pub fn tidy(mut self) -> Self {
        if !self.pull_request {
            self.approvals = 0;
            self.conversations = false;
        }
        self
    }

    /// GitHub would accept a ruleset without rules, but it protects nothing.
    pub fn is_empty(&self) -> bool {
        *self == Wish::default()
    }

    pub fn is_possible(&self) -> bool {
        let fits = |name: &String| !name.trim().is_empty() && !name.chars().any(char::is_control);
        self.approvals <= MOST_APPROVALS && self.checks.iter().all(fits)
    }
}

/// Whether demands belong to those that can be changed here.
pub fn can_change(demand: &Demand) -> bool {
    matches!(
        demand,
        Demand::NoForcePush
            | Demand::NoDeletion
            | Demand::Signatures
            | Demand::NoMergeCommits
            | Demand::Conversations
            | Demand::PullRequest(_)
            | Demand::Checks { .. }
    )
}

/// What is known about the project, as far as it could be found out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// How many people may push. `None` if nobody knows.
    pub people: Option<u64>,
    /// Commits of this project are signed.
    pub signs: Option<bool>,
    /// Checks that have run lately. `None` if nobody knows.
    pub ran: Option<BTreeSet<String>>,
    pub private: bool,
}

/// Said before a rule counts, because it can shut out whoever sets it up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Warning {
    /// Nobody can approve a pull request of their own.
    Alone { approvals: u64 },
    /// Signatures are demanded, and this project does not sign.
    Unsigned,
    /// A check that never runs keeps everybody from merging for ever.
    NeverRan { names: Vec<String> },
    /// Only a paid plan makes GitHub follow the rules there.
    Private,
}

/// Only what is new since `before` is worth a warning.
pub fn warnings(before: &Wish, after: &Wish, around: &Surroundings) -> Vec<Warning> {
    let mut found = Vec::new();
    if let Some(people) = around.people
        && after.approvals > before.approvals
        && people <= after.approvals
    {
        let approvals = after.approvals;
        found.push(Warning::Alone { approvals });
    }
    if after.signatures && !before.signatures && around.signs == Some(false) {
        found.push(Warning::Unsigned);
    }
    if let Some(ran) = &around.ran {
        let added = after.checks.difference(&before.checks);
        let names: Vec<String> = added.filter(|name| !ran.contains(*name)).cloned().collect();
        if !names.is_empty() {
            found.push(Warning::NeverRan { names });
        }
    }
    if around.private && !after.is_empty() {
        found.push(Warning::Private);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::PullRequest;
    use super::*;

    fn names(all: &[&str]) -> BTreeSet<String> {
        all.iter().map(|&name| name.to_owned()).collect()
    }

    fn asks(approvals: u64) -> Wish {
        Wish {
            pull_request: true,
            approvals,
            ..Wish::default()
        }
    }

    #[test]
    fn reads_what_it_can_change_and_leaves_out_the_rest() {
        let checks = |all: &[&str]| Demand::Checks {
            names: names(all).into_iter().collect(),
            up_to_date: true,
            not_for_new: false,
        };
        let demands = [
            Demand::NoForcePush,
            Demand::PullRequest(PullRequest {
                approvals: 2,
                ..PullRequest::default()
            }),
            checks(&["build", "test"]),
            checks(&["lint"]),
            Demand::MergeQueue,
        ];
        let wanted = Wish {
            no_force_push: true,
            checks: names(&["build", "lint", "test"]),
            ..asks(2)
        };
        assert_eq!(Wish::of(&demands), wanted);
        assert!(!can_change(&Demand::MergeQueue) && demands[..4].iter().all(can_change));
    }

    #[test]
    fn the_strictest_wins() {
        let both = Wish::recommended().and(&Wish {
            checks: names(&["build"]),
            ..asks(1)
        });
        assert!(both.no_force_push && both.no_deletion && both.pull_request);
        assert_eq!((both.approvals, both.checks.len()), (1, 1));
        assert_eq!(both.and(&asks(3)).approvals, 3);
    }

    #[test]
    fn nobody_approves_without_a_pull_request() {
        let odd = Wish {
            pull_request: false,
            conversations: true,
            ..asks(2)
        };
        assert!(odd.tidy().is_empty());
        assert!(!asks(11).is_possible() && asks(10).is_possible());
        let nameless = Wish {
            checks: names(&[" "]),
            ..Wish::default()
        };
        assert!(!nameless.is_possible());
    }

    #[test]
    fn warns_before_somebody_shuts_themselves_out() {
        let around = Surroundings {
            people: Some(1),
            signs: Some(false),
            ran: Some(names(&["build"])),
            private: false,
        };
        let strict = Wish {
            signatures: true,
            checks: names(&["build", "biuld"]),
            ..asks(1)
        };
        let typo = vec!["biuld".to_owned()];
        assert_eq!(
            warnings(&Wish::default(), &strict, &around),
            [
                Warning::Alone { approvals: 1 },
                Warning::Unsigned,
                Warning::NeverRan { names: typo }
            ]
        );
        // It is like that already, or nobody knows.
        assert!(warnings(&strict, &strict, &around).is_empty());
        let nobody_knows = Surroundings::default();
        assert!(warnings(&Wish::default(), &strict, &nobody_knows).is_empty());
        let two = Surroundings {
            people: Some(2),
            ..Surroundings::default()
        };
        assert!(warnings(&Wish::default(), &asks(1), &two).is_empty());
        let private = Surroundings {
            private: true,
            ..Surroundings::default()
        };
        let quiet = warnings(&Wish::default(), &Wish::recommended(), &private);
        assert_eq!(quiet, [Warning::Private]);
        // Taking rules away shuts nobody out.
        assert!(warnings(&strict, &Wish::default(), &around).is_empty());
    }
}
