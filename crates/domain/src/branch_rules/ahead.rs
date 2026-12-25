//! Whether GitHub would stop something, judged from the rules of the branch.
//! Only what is certain on this computer is called certain (ADR-0048).

use serde::Serialize;

use super::{Demand, Exception, Match, Origin, PatternOf, PullRequest, Reviews, Rule, RuleSet};

/// What a push does to a branch on GitHub.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arrival {
    pub branch: String,
    pub deletes: bool,
    /// The branch is not there yet.
    pub creates: bool,
    /// Commits that are there now would be gone.
    pub replaces: bool,
    /// New commits, and how many of them join two lines or have no signature.
    pub commits: u32,
    pub merges: u32,
    pub unsigned: u32,
    /// The branch is there, but nobody here knows what it has. Then some of
    /// these commits may be there already.
    pub guessed: bool,
}

/// What is known about a pull request that GitHub does not merge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Candidate {
    /// GitHub says that the reviews are enough.
    pub approved: bool,
    /// People who agree and whose opinion counts.
    pub approvals: u64,
    /// Somebody wants changes.
    pub changes: bool,
    /// Names of the checks that are through.
    pub passed: Vec<String>,
}

/// The worst comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Blocked,
    /// It depends on something that only GitHub knows.
    Maybe,
    /// The rule forbids it, but not for this account.
    Excepted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Obstacle {
    pub verdict: Verdict,
    pub rule: Rule,
    pub origin: Origin,
    pub owner: String,
    /// Name of the ruleset.
    pub set: String,
    pub page: String,
}

/// What stands in the way of a push. Empty if nothing does.
pub fn before_push(sets: &[RuleSet], arrival: &Arrival) -> Vec<Obstacle> {
    collect(sets, |rule| {
        let Some(verdict) = stops_push(&rule.demand, arrival) else {
            return Vec::new();
        };
        let verdict = match (rule.exception, verdict) {
            // Being on the list is the usual case, not an exception.
            (Exception::Always, _) if rule.demand == Demand::ChosenPeople => return Vec::new(),
            (Exception::Always, Verdict::Blocked) => Verdict::Excepted,
            // It gets through, whatever GitHub finds.
            (Exception::Always, _) => return Vec::new(),
            (Exception::Unknown, _) => Verdict::Maybe,
            // Pushing is not merging a pull request.
            (Exception::Never | Exception::PullRequests, verdict) => verdict,
        };
        vec![(verdict, rule.demand.clone())]
    })
}

fn stops_push(demand: &Demand, arrival: &Arrival) -> Option<Verdict> {
    let when = |applies: bool, verdict: Verdict| applies.then_some(verdict);
    let Arrival {
        deletes, creates, ..
    } = *arrival;
    let counted = match arrival.guessed {
        true => Verdict::Maybe,
        false => Verdict::Blocked,
    };
    match demand {
        Demand::NoDeletion => when(deletes, Verdict::Blocked),
        Demand::Unknown { .. } => Some(Verdict::Maybe),
        // Whether a lock also stops a new branch is not written down.
        Demand::Locked if creates => Some(Verdict::Maybe),
        Demand::Locked => Some(Verdict::Blocked),
        // Nothing else is about deleting.
        _ if deletes => None,
        Demand::NoForcePush => when(arrival.replaces, Verdict::Blocked),
        Demand::NoCreation => when(creates, Verdict::Blocked),
        Demand::NoUpdate | Demand::ChosenPeople => when(!creates, Verdict::Blocked),
        Demand::NoMergeCommits => when(arrival.merges > 0, counted),
        Demand::Signatures if arrival.unsigned > 0 => Some(counted),
        // GitHub has to know the key as well.
        Demand::Signatures => when(arrival.commits > 0, Verdict::Maybe),
        Demand::PullRequest(_) if creates => Some(Verdict::Maybe),
        Demand::PullRequest(_) => Some(Verdict::Blocked),
        Demand::Checks {
            not_for_new: true, ..
        } if creates => None,
        Demand::Pattern {
            of: PatternOf::Branch,
            how,
            text,
            not,
        } => {
            let fits = match how {
                Match::StartsWith => arrival.branch.starts_with(text),
                Match::EndsWith => arrival.branch.ends_with(text),
                Match::Contains => arrival.branch.contains(text),
                Match::Regex => return Some(Verdict::Maybe),
            };
            when(fits == *not, Verdict::Maybe)
        }
        // Only about pull requests, or only a request.
        Demand::Conversations
        | Demand::MergeWays { .. }
        | Demand::CopilotReview
        | Demand::Reviews(_) => None,
        Demand::Checks { .. }
        | Demand::Deployments { .. }
        | Demand::MergeQueue
        | Demand::Workflows { .. }
        | Demand::Scans { .. }
        | Demand::Quality
        | Demand::Coverage
        | Demand::Licenses
        | Demand::ForTags
        | Demand::Pattern { .. }
        | Demand::Paths { .. }
        | Demand::PathLength { .. }
        | Demand::Extensions { .. }
        | Demand::FileSize { .. } => Some(Verdict::Maybe),
    }
}

/// Which rules keep GitHub from merging. Only asked if GitHub itself says that
/// rules are in the way, so what is missing for certain is the reason.
pub fn before_merge(sets: &[RuleSet], pull: &Candidate) -> Vec<Obstacle> {
    collect(sets, |rule| {
        let mut found = stops_merge(&rule.demand, pull);
        match rule.exception {
            Exception::Always if rule.demand == Demand::ChosenPeople => found.clear(),
            Exception::Always | Exception::PullRequests => {
                found.retain(|(verdict, _)| *verdict == Verdict::Blocked);
                for (verdict, _) in &mut found {
                    *verdict = Verdict::Excepted;
                }
            }
            Exception::Never | Exception::Unknown => {}
        }
        found
    })
}

fn stops_merge(demand: &Demand, pull: &Candidate) -> Vec<(Verdict, Demand)> {
    let as_is = |verdict: Verdict| vec![(verdict, demand.clone())];
    match demand {
        Demand::PullRequest(wanted) => still_to_approve(wanted, pull),
        Demand::Checks { names, .. } if !names.is_empty() => {
            let mut missing = names.clone();
            missing.retain(|name| !pull.passed.contains(name));
            if missing.is_empty() {
                return Vec::new();
            }
            // GitHub says it in another way if the branch is not up to date.
            let rest = Demand::Checks {
                names: missing,
                up_to_date: false,
                not_for_new: false,
            };
            vec![(Verdict::Blocked, rest)]
        }
        Demand::NoUpdate | Demand::ChosenPeople | Demand::Locked => as_is(Verdict::Blocked),
        // Not about merging, or about how, which can be chosen.
        Demand::NoForcePush
        | Demand::NoDeletion
        | Demand::NoCreation
        | Demand::NoMergeCommits
        | Demand::MergeWays { .. }
        | Demand::CopilotReview => Vec::new(),
        _ => as_is(Verdict::Maybe),
    }
}

/// Not what the rule wants in general, but what is missing here.
fn still_to_approve(wanted: &PullRequest, pull: &Candidate) -> Vec<(Verdict, Demand)> {
    if wanted.approvals == 0 && !wanted.code_owners && !wanted.last_push {
        return Vec::new();
    }
    let certain = Reviews {
        changes: pull.changes,
        approvals: match pull.approved {
            true => 0,
            false => wanted.approvals.saturating_sub(pull.approvals),
        },
        ..Reviews::default()
    };
    // Whose approvals there are is not read, so these can be there already.
    let perhaps = Reviews {
        code_owners: wanted.code_owners && !pull.approved,
        last_push: wanted.last_push,
        ..Reviews::default()
    };
    let both = [(Verdict::Blocked, certain), (Verdict::Maybe, perhaps)];
    let found = both
        .into_iter()
        .filter(|(_, lacks)| *lacks != Reviews::default());
    found
        .map(|(verdict, lacks)| (verdict, Demand::Reviews(lacks)))
        .collect()
}

fn collect(sets: &[RuleSet], judge: impl Fn(&Rule) -> Vec<(Verdict, Demand)>) -> Vec<Obstacle> {
    let mut found = Vec::new();
    for set in sets {
        for rule in &set.rules {
            for (verdict, demand) in judge(rule) {
                found.push(Obstacle {
                    verdict,
                    rule: Rule {
                        demand,
                        exception: rule.exception,
                    },
                    origin: set.origin,
                    owner: set.owner.clone(),
                    set: set.name.clone(),
                    page: set.page.clone(),
                });
            }
        }
    }
    found.sort_by_key(|obstacle| obstacle.verdict);
    found
}
