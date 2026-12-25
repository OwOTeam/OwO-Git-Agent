use super::*;
use Verdict::{Blocked, Excepted, Maybe};

fn set(rules: &[(Demand, Exception)]) -> Vec<RuleSet> {
    let rules = rules.iter().map(|(demand, exception)| Rule {
        demand: demand.clone(),
        exception: *exception,
    });
    vec![RuleSet {
        id: None,
        origin: Origin::Repository,
        owner: String::new(),
        name: "Keep main".to_owned(),
        page: String::new(),
        rules: rules.collect(),
    }]
}

fn push(demand: &Demand, exception: Exception, arrival: &Arrival) -> Option<Verdict> {
    let found = before_push(&set(&[(demand.clone(), exception)]), arrival);
    found.first().map(|obstacle| obstacle.verdict)
}

fn checks(names: &[&str]) -> Demand {
    Demand::Checks {
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        up_to_date: false,
        not_for_new: true,
    }
}

fn approvals(approvals: u64) -> Demand {
    Demand::PullRequest(PullRequest {
        approvals,
        ..PullRequest::default()
    })
}

fn future() -> Demand {
    Demand::Unknown {
        name: "future_rule".to_owned(),
    }
}

/// Everybody's push: two new commits, both signed.
fn usual() -> Arrival {
    Arrival {
        branch: "main".to_owned(),
        commits: 2,
        ..Arrival::default()
    }
}

#[test]
fn every_rule_with_every_kind_of_push() {
    let plain = usual();
    let force = Arrival {
        replaces: true,
        ..usual()
    };
    let delete = Arrival {
        branch: "main".to_owned(),
        deletes: true,
        ..Arrival::default()
    };
    let unsigned = Arrival {
        unsigned: 1,
        ..usual()
    };
    let merging = Arrival {
        merges: 1,
        ..usual()
    };
    let new = Arrival {
        creates: true,
        ..usual()
    };
    let arrivals = [plain, force, delete, unsigned, merging, new];
    const NO: Option<Verdict> = None;
    const YES: Option<Verdict> = Some(Blocked);
    const HM: Option<Verdict> = Some(Maybe);
    // In the order above: plain, force, delete, unsigned, merge commit, new.
    let table = [
        (Demand::NoForcePush, [NO, YES, NO, NO, NO, NO]),
        (Demand::NoDeletion, [NO, NO, YES, NO, NO, NO]),
        (Demand::NoCreation, [NO, NO, NO, NO, NO, YES]),
        (Demand::NoUpdate, [YES, YES, NO, YES, YES, NO]),
        (Demand::ChosenPeople, [YES, YES, NO, YES, YES, NO]),
        (Demand::Locked, [YES, YES, YES, YES, YES, HM]),
        (Demand::NoMergeCommits, [NO, NO, NO, NO, YES, NO]),
        (Demand::Signatures, [HM, HM, NO, YES, HM, HM]),
        (approvals(1), [YES, YES, NO, YES, YES, HM]),
        (approvals(0), [YES, YES, NO, YES, YES, HM]),
        (checks(&["build"]), [HM, HM, NO, HM, HM, NO]),
        (Demand::MergeQueue, [HM, HM, NO, HM, HM, HM]),
        (Demand::FileSize { most: 5 }, [HM, HM, NO, HM, HM, HM]),
        (Demand::Conversations, [NO; 6]),
        (Demand::CopilotReview, [NO; 6]),
        (Demand::ForTags, [HM, HM, NO, HM, HM, HM]),
        (future(), [HM; 6]),
    ];
    for (demand, expected) in table {
        for (arrival, expected) in arrivals.iter().zip(expected) {
            let found = push(&demand, Exception::Never, arrival);
            assert_eq!(found, expected, "{demand:?} {arrival:?}");
        }
    }
}

#[test]
fn exceptions_count_only_where_they_are_certain() {
    let force = Arrival {
        replaces: true,
        ..usual()
    };
    let verdict = |exception| push(&Demand::NoForcePush, exception, &force);
    assert_eq!(verdict(Exception::Always), Some(Excepted));
    assert_eq!(verdict(Exception::PullRequests), Some(Blocked));
    assert_eq!(verdict(Exception::Unknown), Some(Maybe));
    // Nothing to say if it gets through in any case.
    assert_eq!(push(&future(), Exception::Always, &force), None);
    assert_eq!(push(&Demand::ChosenPeople, Exception::Always, &force), None);
}

#[test]
fn the_name_of_a_branch_is_compared_here() {
    let named = |how, text: &str, not| Demand::Pattern {
        of: PatternOf::Branch,
        how,
        text: text.to_owned(),
        not,
    };
    let judge = |demand| push(&demand, Exception::Never, &usual());
    assert_eq!(judge(named(Match::StartsWith, "ma", false)), None);
    assert_eq!(judge(named(Match::StartsWith, "feat/", false)), Some(Maybe));
    assert_eq!(judge(named(Match::Contains, "ai", true)), Some(Maybe));
    assert_eq!(judge(named(Match::EndsWith, "x", true)), None);
    assert_eq!(judge(named(Match::Regex, "^main$", false)), Some(Maybe));
}

#[test]
fn the_worst_comes_first_and_says_where_it_is_from() {
    let sets = set(&[
        (Demand::Signatures, Exception::Never),
        (Demand::NoMergeCommits, Exception::Always),
        (Demand::NoForcePush, Exception::Never),
    ]);
    let arrival = Arrival {
        replaces: true,
        merges: 1,
        ..usual()
    };
    let found = before_push(&sets, &arrival);
    let verdicts: Vec<_> = found.iter().map(|obstacle| obstacle.verdict).collect();
    assert_eq!(verdicts, [Blocked, Maybe, Excepted]);
    assert_eq!(found[0].rule.demand, Demand::NoForcePush);
    assert_eq!(found[0].set, "Keep main");
}

#[test]
fn what_nobody_knows_here_is_not_claimed() {
    let arrival = Arrival {
        merges: 1,
        unsigned: 1,
        guessed: true,
        ..usual()
    };
    for demand in [Demand::NoMergeCommits, Demand::Signatures] {
        assert_eq!(push(&demand, Exception::Never, &arrival), Some(Maybe));
    }
    // This does not depend on what is there.
    let update = push(&Demand::NoUpdate, Exception::Never, &arrival);
    assert_eq!(update, Some(Blocked));
}

fn missing(sets: &[RuleSet], pull: &Candidate) -> Vec<(Verdict, Demand)> {
    let found = before_merge(sets, pull).into_iter();
    found
        .map(|obstacle| (obstacle.verdict, obstacle.rule.demand))
        .collect()
}

#[test]
fn a_blocked_pull_request_names_what_is_missing() {
    let sets = set(&[
        (Demand::NoForcePush, Exception::Never),
        (checks(&["build", "test"]), Exception::Never),
        (approvals(2), Exception::Never),
        (Demand::Conversations, Exception::Never),
    ]);
    let one_passed = Candidate {
        approvals: 1,
        passed: vec!["build".to_owned()],
        ..Candidate::default()
    };
    let conversations = (Maybe, Demand::Conversations);
    let test = Demand::Checks {
        names: vec!["test".to_owned()],
        up_to_date: false,
        not_for_new: false,
    };
    let one_more = Demand::Reviews(Reviews {
        approvals: 1,
        ..Reviews::default()
    });
    assert_eq!(
        missing(&sets, &one_passed),
        [(Blocked, test), (Blocked, one_more), conversations.clone()]
    );
    // Everything that can be seen from here is there.
    let ready = Candidate {
        approved: true,
        passed: vec!["build".to_owned(), "test".to_owned()],
        ..Candidate::default()
    };
    assert_eq!(missing(&sets, &ready), [conversations]);
}

#[test]
fn enough_approvals_can_still_be_the_wrong_ones() {
    let strict = PullRequest {
        approvals: 1,
        code_owners: true,
        last_push: true,
        ..PullRequest::default()
    };
    let sets = set(&[(Demand::PullRequest(strict), Exception::Never)]);
    let approved_once = Candidate {
        approvals: 1,
        ..Candidate::default()
    };
    let people = Reviews {
        code_owners: true,
        last_push: true,
        ..Reviews::default()
    };
    let perhaps = (Maybe, Demand::Reviews(people));
    assert_eq!(
        missing(&sets, &approved_once),
        std::slice::from_ref(&perhaps)
    );

    let unhappy = Candidate {
        changes: true,
        ..approved_once
    };
    let changes = Reviews {
        changes: true,
        ..Reviews::default()
    };
    let wants_changes = (Blocked, Demand::Reviews(changes));
    assert_eq!(missing(&sets, &unhappy), [wants_changes, perhaps]);

    // A rule that only wants a pull request is met by there being one.
    let only_one = set(&[(approvals(0), Exception::Never)]);
    assert_eq!(missing(&only_one, &Candidate::default()), []);
}

#[test]
fn whoever_may_merge_anyway_is_told_so() {
    for exception in [Exception::Always, Exception::PullRequests] {
        let sets = set(&[(approvals(1), exception), (future(), exception)]);
        let found = before_merge(&sets, &Candidate::default());
        let verdicts: Vec<_> = found.iter().map(|obstacle| obstacle.verdict).collect();
        assert_eq!(verdicts, [Excepted]);
    }
}
