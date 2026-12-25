//! What the older protection demands although a ruleset demands it as well.

use super::{Demand, Exception, RuleSet};

/// These would still count if the older protection were deleted. A ruleset
/// from which the account is an exception does not replace anything.
pub fn repeated(older: &RuleSet, sets: &[RuleSet]) -> Vec<Demand> {
    let rules = || sets.iter().flat_map(|set| &set.rules);
    let is_replaced = |old: &Demand| {
        rules().any(|rule| rule.exception == Exception::Never && is_as_strict(&rule.demand, old))
    };
    let demands = older.rules.iter().map(|rule| &rule.demand);
    demands.filter(|old| is_replaced(old)).cloned().collect()
}

fn is_as_strict(new: &Demand, old: &Demand) -> bool {
    match (new, old) {
        // Nobody knows what they say.
        (_, Demand::Unknown { .. } | Demand::ChosenPeople | Demand::ForTags) => false,
        (Demand::PullRequest(new), Demand::PullRequest(old)) => {
            new.approvals >= old.approvals
                && new.code_owners >= old.code_owners
                && new.last_push >= old.last_push
                && new.again >= old.again
                && !old.more
        }
        (
            Demand::Checks {
                names, up_to_date, ..
            },
            Demand::Checks {
                names: old,
                up_to_date: before,
                ..
            },
        ) => up_to_date >= before && old.iter().all(|name| names.contains(name)),
        (new, old) => new == old,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Origin, PullRequest, Rule};
    use super::*;

    fn set(exception: Exception, demands: &[Demand]) -> RuleSet {
        let rules = demands.iter().map(|demand| Rule {
            demand: demand.clone(),
            exception,
        });
        RuleSet {
            id: None,
            origin: Origin::Repository,
            owner: String::new(),
            name: String::new(),
            page: String::new(),
            rules: rules.collect(),
        }
    }

    fn approvals(approvals: u64, more: bool) -> Demand {
        Demand::PullRequest(PullRequest {
            approvals,
            more,
            ..PullRequest::default()
        })
    }

    #[test]
    fn says_what_would_still_count() {
        let older = [Demand::NoForcePush, Demand::NoDeletion, approvals(1, false)];
        let older = set(Exception::Unknown, &older);
        let new = set(
            Exception::Never,
            &[Demand::NoForcePush, approvals(2, false)],
        );
        let wanted = [Demand::NoForcePush, approvals(1, false)];
        assert_eq!(repeated(&older, &[new]), wanted);
        // Less strict, or not for this account.
        let weak = set(Exception::Never, &[approvals(0, false)]);
        let not_me = set(Exception::Always, &[Demand::NoForcePush]);
        assert!(repeated(&older, &[weak, not_me]).is_empty());
        // There is more to it, and nobody knows what.
        let odd = set(Exception::Unknown, &[approvals(1, true)]);
        let same = set(Exception::Never, &[approvals(1, true)]);
        assert!(repeated(&odd, &[same]).is_empty());
    }
}
