mod mended;

use std::collections::BTreeSet;

use super::*;

/// Milliseconds since 1970, so that nothing begins at zero.
const T: i64 = 1_000_000_000;
const LOST_AFTER: i64 = 600_000;

fn who(helper: Option<&str>) -> Who {
    Who {
        agent: Agent::Claude,
        talk: "a".to_owned(),
        helper: helper.map(str::to_owned),
    }
}

fn step(at: i64, what: Happened) -> Step {
    Step {
        who: who(None),
        at: T + at,
        folder: "/p".to_owned(),
        what,
    }
}

fn runs() -> Deed {
    Deed::Runs {
        category: Category::Test,
        operation: None,
    }
}

fn began(id: &str, deed: Deed) -> Happened {
    let id = id.to_owned();
    Happened::Began { id, deed }
}

fn ended(id: &str) -> Happened {
    Happened::Ended { id: id.to_owned() }
}

fn rested() -> Happened {
    Happened::Rested { background: 0 }
}

fn live(steps: &[(i64, Happened)]) -> Live {
    let mut live = Live::default();
    for (at, what) in steps {
        live.take("shop", step(*at, what.clone()));
    }
    live
}

/// What the conversation does, and since when.
fn now(live: &Live, at: i64) -> (Now, i64) {
    let seen = live.seen("shop", T + at);
    let main = seen.iter().find(|seen| seen.who.helper.is_none()).unwrap();
    (main.now.clone(), main.since * 1000 - T)
}

#[test]
fn a_turn_from_its_beginning_to_its_end() {
    let mut told = live(&[(0, Happened::Asked)]);
    assert_eq!(now(&told, 1000), (Now::Thinks, 0));
    told.take("shop", step(2000, began("1", runs())));
    assert_eq!(now(&told, 900_000), (Now::Does { deed: runs() }, 2000));
    told.take("shop", step(901_000, ended("1")));
    assert_eq!(now(&told, 902_000), (Now::Thinks, 901_000));
    told.take("shop", step(903_000, Happened::Rested { background: 2 }));
    assert_eq!(now(&told, 904_000), (Now::Rests { background: 2 }, 903_000));
}

#[test]
fn each_end_of_a_turn_has_its_own_word() {
    let why = Reason::Limit;
    for (what, expected) in [
        (Happened::Stopped, Now::Stopped),
        (Happened::Broke { why }, Now::Broke { why }),
        (rested(), Now::Rests { background: 0 }),
    ] {
        let told = live(&[
            (0, Happened::Asked),
            (1000, began("1", runs())),
            (2000, what),
        ]);
        assert_eq!(now(&told, 3000).0, expected);
    }
    let told = live(&[(0, Happened::Asked), (1000, Happened::Left)]);
    assert!(told.seen("shop", T + 2000).is_empty());
}

#[test]
fn the_order_in_which_messages_arrive_does_not_matter() {
    let steps = [
        (0, Happened::Asked),
        (1000, began("1", Deed::Reads)),
        (1005, ended("1")),
        (3000, rested()),
    ];
    // Each two neighbours, the other way round.
    for index in 0..steps.len() - 1 {
        let mut steps = steps.clone();
        steps.swap(index, index + 1);
        let told = live(&steps);
        assert_eq!(
            now(&told, 4000),
            (Now::Rests { background: 0 }, 3000),
            "{index}"
        );
    }
    // The end of a turn does not end the next one.
    let told = live(&[
        (0, Happened::Asked),
        (5000, Happened::Asked),
        (3000, rested()),
    ]);
    assert_eq!(now(&told, 6000).0, Now::Thinks);
}

#[test]
fn a_step_that_comes_too_late_does_not_begin_a_turn() {
    let late = [
        (0, Happened::Asked),
        (3000, rested()),
        (3100, began("1", runs())),
    ];
    assert_eq!(now(&live(&late), 9000).0, Now::Rests { background: 0 });
    // Something in the background has woken it up.
    let woken = [
        (0, Happened::Asked),
        (3000, rested()),
        (60_000, began("1", runs())),
    ];
    assert_eq!(
        now(&live(&woken), 61_000),
        (Now::Does { deed: runs() }, 60_000)
    );
    let closed = [
        (0, Happened::Asked),
        (3000, Happened::Left),
        (2990, ended("1")),
    ];
    assert!(live(&closed).seen("shop", T + 4000).is_empty());
}

#[test]
fn a_permission_counts_when_it_was_not_given_at_once() {
    let wants = Happened::Wants { deed: runs() };
    for steps in [
        [(1000, began("1", runs())), (1010, wants.clone())],
        [(1010, wants.clone()), (1020, began("1", runs()))],
    ] {
        let mut told = live(&[(0, Happened::Asked)]);
        for (at, what) in steps {
            told.take("shop", step(at, what));
        }
        assert!(matches!(now(&told, 3000).0, Now::Does { .. }));
        assert_eq!(now(&told, 8000).0, Now::Asks { deed: runs() });
        told.take("shop", step(9000, ended("1")));
        assert_eq!(now(&told, 20_000).0, Now::Thinks);
    }
}

#[test]
fn a_question_waits_from_the_beginning() {
    for deed in [Deed::Questions, Deed::ShowsPlan] {
        let told = live(&[(0, Happened::Asked), (1000, began("1", deed.clone()))]);
        assert_eq!(now(&told, 1000), (Now::Asks { deed }, 1000));
    }
}

#[test]
fn of_several_steps_the_latest_is_shown() {
    let steps = [
        (0, Happened::Asked),
        (1000, began("1", runs())),
        (2000, began("2", Deed::Reads)),
    ];
    let mut told = live(&steps);
    assert_eq!(now(&told, 3000).0, Now::Does { deed: Deed::Reads });
    told.take("shop", step(3000, ended("2")));
    assert_eq!(now(&told, 4000).0, Now::Does { deed: runs() });
}

#[test]
fn silence_is_only_strange_when_nothing_is_at_work() {
    let told = live(&[(0, Happened::Asked)]);
    assert_eq!(now(&told, LOST_AFTER - 1000).0, Now::Thinks);
    assert_eq!(now(&told, LOST_AFTER).0, Now::Unclear);
    let told = live(&[(0, Happened::Asked), (1, began("1", runs()))]);
    assert_eq!(now(&told, 3 * LOST_AFTER).0, Now::Does { deed: runs() });
}

#[test]
fn helpers_have_a_state_of_their_own_and_end_with_their_conversation() {
    let helper = |at, what| Step {
        who: who(Some("h")),
        ..step(at, what)
    };
    let of = |told: &Live, at| {
        let seen = told.seen("shop", T + at);
        let helper = seen.into_iter().find(|seen| seen.who.helper.is_some());
        helper.map(|seen| seen.now)
    };
    let mut told = live(&[(0, Happened::Asked)]);
    told.take("shop", helper(1000, Happened::HelperBegan));
    told.take("shop", helper(2000, began("1", runs())));
    // The conversation goes on, whatever its helper does.
    assert_eq!(now(&told, 2500).0, Now::Thinks);
    assert_eq!(of(&told, 2500), Some(Now::Does { deed: runs() }));
    // It rests while the helper works in the background.
    told.take("shop", step(3000, rested()));
    assert_eq!(of(&told, 3500), Some(Now::Does { deed: runs() }));
    told.take("shop", step(4000, Happened::Stopped));
    assert_eq!(of(&told, 4500), Some(Now::Stopped));
    // It was not stopped after all.
    told.take("shop", helper(6000, began("2", runs())));
    assert_eq!(of(&told, 6500), Some(Now::Does { deed: runs() }));
    told.take("shop", step(7000, Happened::Left));
    assert_eq!(of(&told, 7500), None);
}

#[test]
fn projects_are_kept_apart_and_forgotten_one_by_one() {
    let mut told = live(&[(0, Happened::Asked)]);
    let other = Step {
        who: Who {
            agent: Agent::Codex,
            ..who(None)
        },
        ..step(0, Happened::Asked)
    };
    told.take("other", other);
    assert_eq!(told.seen("shop", T).len(), 1);
    told.forget("shop");
    assert!(told.seen("shop", T).is_empty());
    assert_eq!(told.seen("other", T).len(), 1);
}

#[test]
fn memory_has_an_end() {
    let mut told = Live::default();
    for number in 0..1000 {
        let mut step = step(number, Happened::Asked);
        step.who.talk = number.to_string();
        told.take("shop", step);
        told.take(
            "shop",
            self::step(number, began(&number.to_string(), runs())),
        );
        told.take("shop", self::step(number, ended(&format!("x{number}"))));
    }
    let seen = told.seen("shop", T + 1000);
    assert!(seen.len() <= 500, "{}", seen.len());
    assert!(seen.iter().any(|seen| seen.who.talk == "999"));
    // After a day, only the records know about it.
    assert!(told.seen("shop", T + 25 * 3_600_000).is_empty());
}

#[test]
fn what_cannot_come_from_a_hook_is_turned_away() {
    let with_id = |id: &str| step(0, began(id, runs())).checked(T);
    assert!(with_id("toolu_01").is_some());
    for id in ["", "a b", "a\nb", "ü", &"x".repeat(500)] {
        assert!(with_id(id).is_none(), "{id}");
    }
    let mut nobody = step(0, Happened::Asked);
    nobody.who.talk = String::new();
    assert!(nobody.checked(T).is_none());
    let mut far = step(0, Happened::Asked);
    far.folder = "/x".repeat(5000);
    assert!(far.checked(T).is_none());
}

#[test]
fn a_wrong_clock_and_strange_names_do_no_harm() {
    let at = |at| step(at, Happened::Asked).checked(T).unwrap().at;
    assert_eq!(at(-2000), T - 2000);
    assert_eq!(at(9_000_000), T);
    let tool = "a\u{202e}\n".to_owned() + &"b".repeat(500);
    let step = step(0, began("1", Deed::Uses { tool })).checked(T).unwrap();
    let Happened::Began {
        deed: Deed::Uses { tool },
        ..
    } = step.what
    else {
        panic!("{step:?}")
    };
    assert!(
        tool.starts_with("a b") && tool.chars().count() == 40,
        "{tool}"
    );
    let file = File {
        folder: None,
        path: "/p/a".to_owned(),
    };
    let files = vec![file; 90];
    let step = self::step(0, began("1", Deed::Edits { files })).checked(T);
    let Some(Happened::Began {
        deed: Deed::Edits { files },
        ..
    }) = step.map(|step| step.what)
    else {
        panic!("the step is gone")
    };
    assert_eq!(files.len(), 20);
}

#[test]
fn the_user_can_say_that_a_question_was_answered() {
    let wants = || Happened::Wants { deed: runs() };
    let mut live = live(&[
        (0, Happened::Asked),
        (1000, began("1", runs())),
        (1500, wants()),
    ]);
    // Times are shown in whole seconds, and the answer brings that one back.
    assert_eq!(now(&live, 9000), (Now::Asks { deed: runs() }, 1000));
    let since = (T + 1500) / 1000;
    // Another project, another conversation, or a question from before.
    assert!(!live.answered("other", &who(None), since));
    assert!(!live.answered("shop", &who(Some("h")), since));
    assert!(!live.answered("shop", &who(None), since - 1));
    assert!(live.answered("shop", &who(None), since));
    assert_eq!(now(&live, 9000), (Now::Does { deed: runs() }, 1000));
    assert!(!live.answered("shop", &who(None), since));
    // The same step asks once more, and waits again.
    live.take("shop", step(20_000, wants()));
    assert_eq!(now(&live, 27_000).0, Now::Asks { deed: runs() });
}

#[test]
fn only_a_turn_that_is_not_over_is_worth_a_look() {
    let is_going = |steps: &[(i64, Happened)], at| !live(steps).unfinished(T + at).is_empty();
    let goes_on_after = |end| is_going(&[(0, Happened::Asked), (1000, end)], 2000);
    let login = Reason::Login;
    let ends = [
        rested(),
        Happened::Stopped,
        Happened::Left,
        Happened::Broke { why: login },
    ];
    for end in ends {
        assert!(!goes_on_after(end.clone()), "{end:?}");
    }
    // Something in the background is not over, and a used up plan is still shown.
    assert!(goes_on_after(Happened::Rested { background: 1 }));
    let limit = Reason::Limit;
    assert!(goes_on_after(Happened::Broke { why: limit }));
    // A long test gives no sign. A model that is silent for so long is gone.
    let tests = [(0, Happened::Asked), (1000, began("1", runs()))];
    assert!(is_going(&tests, 3 * LOST_AFTER));
    assert!(is_going(&tests[..1], 1000));
    assert!(!is_going(&tests[..1], 3 * LOST_AFTER));
    let day = 24 * 3_600_000;
    assert!(!is_going(&tests, day + 1000));
}

#[test]
fn an_agent_without_a_hook_is_forgotten() {
    let mut live = live(&[(0, Happened::Asked)]);
    assert_eq!(live.projects(), BTreeSet::from(["shop"]));
    live.forget_agent(Agent::Codex);
    assert_eq!(live.projects().len(), 1);
    live.forget_agent(Agent::Claude);
    assert!(live.projects().is_empty());
}

#[test]
fn versions_that_cannot_be_followed_are_known() {
    let read = |said| version_in(said).unwrap_or_default();
    assert_eq!(read("2.1.335 (Claude Code)\n"), "2.1.335");
    assert_eq!(read("codex-cli 0.181.0-alpha.3"), "0.181.0");
    assert_eq!(read("command not found, 12 tries in 1.5 s"), "");
    assert!(is_new_enough(Agent::Claude, "2.1.335") && is_new_enough(Agent::Claude, "2.2.0"));
    assert!(!is_new_enough(Agent::Claude, "2.1.334") && !is_new_enough(Agent::Claude, "1.99.999"));
    let (first, before) = match cfg!(windows) {
        true => ("0.180.0", "0.179.9"),
        false => ("0.150.0", "0.149.9"),
    };
    assert!(is_new_enough(Agent::Codex, first) && !is_new_enough(Agent::Codex, before));
    assert!(!is_new_enough(Agent::Codex, ""));
    assert_eq!(
        (oldest(Agent::Claude), oldest(Agent::Codex)),
        ("2.1.335".into(), first.into())
    );
    let known = ["0.161.0", "0.162.0-alpha.1", "0.162.0", "1.0.0", ""];
    assert_eq!(
        known.map(records_commands),
        [false, true, true, true, false]
    );
}
