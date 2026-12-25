//! Whether GitHub would stop something, judged from the rules of the branch.
//! Only what is certain on this computer is called certain (ADR-0048).

use serde::Serialize;

use super::{Demand, Exception, Match, Origin, PatternOf, Rule, RuleSet};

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
}

/// What is known about a pull request that GitHub does not merge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Candidate {
    pub approved: bool,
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
        let verdict = stops_push(&rule.demand, arrival)?;
        let verdict = match (rule.exception, verdict) {
            (Exception::Always, Verdict::Blocked) => {
                // Being on the list is the usual case, not an exception.
                if rule.demand == Demand::ChosenPeople {
                    return None;
                }
                Verdict::Excepted
            }
            // It gets through, whatever GitHub finds.
            (Exception::Always, _) => return None,
            (Exception::Unknown, _) => Verdict::Maybe,
            // Pushing is not merging a pull request.
            (Exception::Never | Exception::PullRequests, verdict) => verdict,
        };
        Some((verdict, rule.demand.clone()))
    })
}

fn stops_push(demand: &Demand, arrival: &Arrival) -> Option<Verdict> {
    let when = |applies: bool, verdict: Verdict| applies.then_some(verdict);
    let Arrival {
        deletes, creates, ..
    } = *arrival;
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
        Demand::NoMergeCommits => when(arrival.merges > 0, Verdict::Blocked),
        Demand::Signatures if arrival.unsigned > 0 => Some(Verdict::Blocked),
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
        Demand::Conversations | Demand::MergeWays { .. } | Demand::CopilotReview => None,
        Demand::Checks { .. }
        | Demand::Deployments { .. }
        | Demand::MergeQueue
        | Demand::Workflows { .. }
        | Demand::Scans { .. }
        | Demand::Quality
        | Demand::Coverage
        | Demand::Licenses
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
        let (verdict, demand) = stops_merge(&rule.demand, pull)?;
        match (rule.exception, verdict) {
            (Exception::Always, _) if demand == Demand::ChosenPeople => None,
            (Exception::Always | Exception::PullRequests, Verdict::Blocked) => {
                Some((Verdict::Excepted, demand))
            }
            (Exception::Always | Exception::PullRequests, _) => None,
            (_, verdict) => Some((verdict, demand)),
        }
    })
}

fn stops_merge(demand: &Demand, pull: &Candidate) -> Option<(Verdict, Demand)> {
    let as_is = |verdict: Verdict| Some((verdict, demand.clone()));
    match demand {
        Demand::PullRequest(wanted) => {
            let wants_people = wanted.approvals > 0 || wanted.code_owners || wanted.last_push;
            match wants_people && !pull.approved {
                true => as_is(Verdict::Blocked),
                false => None,
            }
        }
        Demand::Checks {
            names,
            up_to_date,
            not_for_new,
        } if !names.is_empty() => {
            let mut missing = names.clone();
            missing.retain(|name| !pull.passed.contains(name));
            let rest = Demand::Checks {
                names: missing.clone(),
                up_to_date: *up_to_date,
                not_for_new: *not_for_new,
            };
            (!missing.is_empty()).then_some((Verdict::Blocked, rest))
        }
        Demand::NoUpdate | Demand::ChosenPeople | Demand::Locked => as_is(Verdict::Blocked),
        // Not about merging, or about how, which can be chosen.
        Demand::NoForcePush
        | Demand::NoDeletion
        | Demand::NoCreation
        | Demand::NoMergeCommits
        | Demand::MergeWays { .. }
        | Demand::CopilotReview => None,
        _ => as_is(Verdict::Maybe),
    }
}

fn collect(sets: &[RuleSet], judge: impl Fn(&Rule) -> Option<(Verdict, Demand)>) -> Vec<Obstacle> {
    let mut found = Vec::new();
    for set in sets {
        for rule in &set.rules {
            let Some((verdict, demand)) = judge(rule) else {
                continue;
            };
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
    found.sort_by_key(|obstacle| obstacle.verdict);
    found
}
