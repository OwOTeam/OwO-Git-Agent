//! Everything beside the states: helpers, waiting, usual times, the past.

use super::*;

#[test]
fn a_helper_ends_with_its_call() {
    let look = |end, to| {
        let what = What::Started {
            title: "Look".to_owned(),
            whom: Some("a".to_owned()),
            helper: true,
        };
        let call = act("c", 0, to, end, what);
        let scene = Scene::new(Presence::Quiet, vec![asked(0), edited(50)], vec![]);
        let seat = Seat {
            played: &scene.played,
            call: Some(&call),
            presence: if end == End::Running {
                Presence::Busy
            } else {
                Presence::Quiet
            },
            stays: &scene.stays,
            wants_permission: false,
            mark: Mark::None,
            is_helper: true,
            now: at(100),
        };
        spells(&seat).pop().unwrap()
    };
    assert_eq!(look(End::Running, None).state, State::Working);
    for (end, state) in [
        (End::Done, State::Done),
        (End::Failed, State::Failed),
        (End::Stopped, State::Halted),
    ] {
        let last = look(end, Some(90));
        assert_eq!((last.state, last.from), (state, at(90)));
    }
    assert_eq!(look(End::Unclear, None).state, State::Unclear);
}

#[test]
fn whoever_sent_others_waits_for_them() {
    let rests = Scene::new(Presence::Idle, vec![asked(0)], vec![said(100)]).spells();
    let work = |from, to| {
        let mut spell = rests[0].clone();
        (spell.from, spell.to) = (at(from), Some(at(to)));
        vec![spell]
    };
    let (one, two) = (work(50, 400), work(200, 300));
    let watched = watch(rests, &[&one, &two]);
    let count = |spell: &Spell| match spell.doing {
        Doing::Watches { count } => count,
        _ => 0,
    };
    let counts: Vec<_> = watched
        .iter()
        .map(|one| (one.from - at(0), count(one)))
        .collect();
    assert_eq!(counts, [(0, 0), (100, 1), (200, 2), (300, 1), (400, 0)]);
    assert_eq!(watched.last().unwrap().state, State::Done);
}

#[test]
fn the_past_stays_as_it_was() {
    let all = vec![
        planned(0, 1, Some("Test")),
        edited(100),
        ran("t", 200, Some(900), End::Done, true),
        edited(1000),
        asked(2000),
        edited(2100),
    ];
    let endings = [said(300), said(1100), said(2200)];
    let moment = |spells: &[Spell], second: i64| {
        let found = spells.iter().rfind(|one| one.from <= at(second));
        found.map(|one| (one.state, one.doing.clone(), one.steps))
    };
    let whole = Scene::new(Presence::Idle, all.clone(), endings.to_vec()).spells();
    for count in 1..all.len() {
        // What was known when this act had just happened, and was over.
        let now = seconds(&all[count - 1].from).unwrap() - at(0);
        let acts = all[..count].iter().filter(|act| act.end == End::Done);
        let known = endings
            .iter()
            .filter(|one| seconds(&one.at).unwrap() < at(now));
        let part = Scene::new(
            Presence::Busy,
            acts.cloned().collect(),
            known.cloned().collect(),
        );
        let part = part.at(now).spells();
        for second in (0..now - SILENT).step_by(50) {
            assert_eq!(
                moment(&part, second),
                moment(&whole, second),
                "{count} {second}"
            );
        }
    }
}

#[test]
fn a_command_finds_its_place_in_the_line() {
    let acts = [
        ran("t", 100, Some(700), End::Done, true),
        ran("u", 4000, Some(4600), End::Done, true),
    ];
    let run = |from, end| Run {
        at: at(from),
        digest: String::new(),
        importance: Importance::Normal,
        waited: 200,
        took: 400,
        end,
        wrote: None,
        state: None,
    };
    let find = |runs: &[Run]| stays(acts.iter().map(|act| (Agent::Claude, act)), &[], runs);
    let found = find(&[run(102, queue::End::NoSpace), run(4300, queue::End::Passed)]);
    let stay = Stay {
        from: at(102),
        to: Some(at(302)),
        is_full: true,
    };
    assert_eq!(found, [("t".to_owned(), stay)].into());
    // Two that fit say nothing about either.
    assert!(find(&[run(101, queue::End::Passed), run(102, queue::End::Passed)]).is_empty());
}

#[test]
fn the_usual_time_needs_a_reason() {
    let took = |id: &str, from: i64, long: i64| ran(id, from, Some(from + long), End::Done, true);
    let none = BTreeMap::new();
    let usual = |acts: &[Act]| {
        let habits = Habits::new(acts.iter(), &none);
        let running = [ran("now", 9000, None, End::Running, true).into()];
        let item = items(&running, &none, &habits).remove(0);
        (item.usual, item.is_long_from.map(|from| from - at(9000)))
    };
    let known = [
        took("1", 0, 100),
        took("2", 1000, 300),
        took("3", 2000, 200),
    ];
    assert_eq!(usual(&known[..1]), (None, None));
    assert_eq!(usual(&known[..2]), (Some(100), None));
    assert_eq!(usual(&known), (Some(200), Some(900)));

    let habits = Habits::new(known.iter(), &none);
    let running = [ran("now", 0, None, End::Running, true).into()];
    let items = items(&running, &none, &habits);
    let long = |chief, now| needs("a", chief, Some(true), &[], &items, at(now));
    assert!(long(false, 800).is_empty() && long(true, 1000).is_empty());
    let what = "Test it".to_owned();
    assert_eq!(long(false, 1000)[0].wish, Wish::Long { what });
}

#[test]
fn a_command_in_the_foreground_stands_in_the_line_too() {
    let stay = Stay {
        from: at(60),
        to: None,
        is_full: false,
    };
    let stays = BTreeMap::from([("t".to_owned(), stay)]);
    let habits = Habits::default();
    let acts = [ran("t", 60, None, End::Running, false).into()];
    let items = items(&acts, &stays, &habits);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].line, Some((at(60), None)));
    assert!(!items[0].beside);
}

#[test]
fn a_used_up_quota_counts_as_long_as_nobody_says_that_it_is_closed() {
    let broke = |why| Spell {
        from: at(60),
        to: None,
        state: State::Failed,
        doing: Doing::Broke {
            why,
            what: String::new(),
        },
        step: None,
        steps: None,
    };
    let counts =
        |why, is_open| !needs("a", false, is_open, &[broke(why)], &[], at(9000)).is_empty();
    let said = [Some(true), None, Some(false)];
    assert_eq!(
        said.map(|open| counts(Why::Limit, open)),
        [true, true, false]
    );
    assert_eq!(
        said.map(|open| counts(Why::Unknown, open)),
        [true, false, false]
    );
}
