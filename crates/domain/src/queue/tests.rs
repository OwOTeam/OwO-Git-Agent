use super::*;

const MINUTE: i64 = 60;

fn ticket(name: &str, asked_at: i64, expected: i64) -> Ticket {
    Ticket {
        id: 0,
        command: name.to_owned(),
        digest: name.to_owned(),
        project: "shop".to_owned(),
        folder: "/shop".to_owned(),
        branch: Some("main".to_owned()),
        who: Who::Terminal,
        importance: Importance::Normal,
        asked_at,
        expected: (expected > 0).then_some(expected),
        jumped_at: None,
        called_at: None,
        lacks_space: false,
        needs: Bytes::both(10),
        started_at: None,
        gave_way: false,
        process: None,
        cancelled: false,
    }
}

/// All of them ask until one may start.
fn next(queue: &mut Queue, now: i64) -> Option<String> {
    let before: Vec<u64> = queue.tickets.iter().map(|one| one.id).collect();
    // Twice: the first round may only have called somebody.
    for id in before.iter().chain(&before) {
        let waited = !queue.find(*id).unwrap().runs();
        if waited && queue.visit(*id, now, 1) == Turn::Go {
            return Some(queue.find(*id).unwrap().command.clone());
        }
    }
    None
}

fn order(queue: &mut Queue, mut now: i64) -> Vec<String> {
    let mut order = Vec::new();
    while let Some(name) = next(queue, now) {
        let ran = queue.tickets.iter().find(|one| one.runs()).unwrap();
        now += ran.expected.unwrap_or(UNKNOWN);
        let id = ran.id;
        queue.leave(id);
        order.push(name);
    }
    order
}

#[test]
fn only_one_runs_at_a_time() {
    let mut queue = Queue::default();
    let first = queue.enter(ticket("first", 0, 60));
    let second = queue.enter(ticket("second", 0, 60));
    assert_eq!(queue.visit(first, 0, 1), Turn::Go);
    // Asking again changes nothing.
    assert_eq!(queue.visit(first, 1, 1), Turn::Go);
    assert_eq!(queue.visit(second, 1, 1), Turn::Wait);
    assert_eq!(queue.visit(second, 1, 2), Turn::Go);
    queue.leave(first);
    assert_eq!(queue.visit(first, 2, 1), Turn::Lost);
}

#[test]
fn importance_comes_before_everything_else() {
    let mut queue = Queue::default();
    for (name, importance) in [
        ("later", Importance::Later),
        ("normal", Importance::Normal),
        ("asked", Importance::Asked),
        ("blocking", Importance::Blocking),
    ] {
        // The more important ones are longer and came later.
        let mut one = ticket(name, importance as i64 * -MINUTE, 60);
        one.expected = Some(600 - 60 * importance as i64);
        one.importance = importance;
        queue.enter(one);
    }
    let names = order(&mut queue, 0);
    assert_eq!(names, ["asked", "blocking", "normal", "later"]);
}

#[test]
fn the_short_one_comes_first_until_the_long_one_has_waited() {
    let mut queue = Queue::default();
    queue.enter(ticket("long", 0, 20 * MINUTE));
    queue.enter(ticket("short", 60, MINUTE));
    // 1.05 against 1.
    assert_eq!(next(&mut queue.clone(), 60).unwrap(), "long");
    // 1.1 against 2.
    assert_eq!(next(&mut queue.clone(), 120).unwrap(), "short");
    // Somebody new starts at 1 again.
    queue.leave(2);
    queue.enter(ticket("new", 10 * MINUTE, MINUTE));
    assert_eq!(next(&mut queue, 10 * MINUTE).unwrap(), "long");
}

#[test]
fn a_command_without_a_record_counts_as_a_long_one() {
    let mut queue = Queue::default();
    queue.enter(ticket("unknown", 0, 0));
    queue.enter(ticket("known", 0, MINUTE));
    assert_eq!(order(&mut queue, 30), ["known", "unknown"]);
}

/// Short ones come without end: each of the others asks for the next one as
/// soon as its last one is done.
#[test]
fn a_long_one_gets_its_turn_in_the_end() {
    const LONG: i64 = 20 * MINUTE;
    for others in [2, 5] {
        let mut queue = Queue::default();
        for _ in 0..others {
            queue.enter(ticket("short", 0, 30));
        }
        queue.enter(ticket("long", 0, LONG));
        let mut now = 0;
        while next(&mut queue, now).unwrap() != "long" {
            let ran = queue.tickets.iter().find(|one| one.runs()).unwrap().id;
            now += 30;
            queue.leave(ran);
            queue.enter(ticket("short", now, 30));
            assert!(now < others * LONG, "it waits for ever");
        }
        // Others really were first.
        assert!(now > 5 * MINUTE, "{now}");
    }
}

/// The reason for this order: shorter waiting than "first come, first served".
#[test]
fn waiting_gets_shorter_on_average() {
    let lengths = [900, 40, 300, 1200, 60, 45, 600, 30, 90, 480, 50, 700];
    let mut queue = Queue::default();
    for (index, length) in lengths.iter().enumerate() {
        queue.enter(ticket(&index.to_string(), index as i64 * 60, *length));
    }
    let start = lengths.len() as i64 * 60;
    let waited = |order: &[usize]| {
        let mut now = start;
        let mut sum = 0;
        for index in order {
            sum += now - *index as i64 * 60;
            now += lengths[*index];
        }
        sum / order.len() as i64
    };
    let order: Vec<usize> = order(&mut queue, start)
        .iter()
        .map(|name| name.parse().unwrap())
        .collect();
    let in_turn: Vec<usize> = (0..lengths.len()).collect();
    assert_eq!(order.len(), in_turn.len());
    let (ours, simple) = (waited(&order), waited(&in_turn));
    assert!(ours * 10 < simple * 8, "{ours} against {simple}");
}

#[test]
fn the_user_can_put_one_in_front() {
    let mut queue = Queue::default();
    let mut asked = ticket("asked", 0, 60);
    asked.importance = Importance::Asked;
    queue.enter(asked);
    let one = queue.enter(ticket("one", 0, 600));
    let two = queue.enter(ticket("two", 0, 600));
    assert!(queue.jump(one, 5));
    assert!(queue.jump(two, 5));
    assert_eq!(queue.find(one).unwrap().importance, Importance::Asked);
    // The last click counts.
    assert_eq!(order(&mut queue, 5), ["two", "one", "asked"]);
    assert!(!queue.jump(one, 6));
}

#[test]
fn whoever_does_not_answer_is_passed_over() {
    let mut queue = Queue::default();
    let halted = queue.enter(ticket("halted", 0, 60));
    let other = queue.enter(ticket("other", 1, 60));
    assert_eq!(queue.visit(other, 10, 1), Turn::Wait);
    assert_eq!(queue.visit(other, 20, 1), Turn::Wait);
    assert_eq!(queue.visit(other, 26, 1), Turn::Go);
    // It goes on later and has not lost its place.
    assert_eq!(queue.visit(halted, 30, 1), Turn::Wait);
    queue.leave(other);
    queue.enter(ticket("new", 31, 60));
    assert_eq!(queue.visit(halted, 32, 1), Turn::Go);
}

/// Ending it could destroy the work of many hours.
#[test]
fn whoever_runs_for_very_long_goes_on_but_lets_the_next_one_start() {
    let mut queue = Queue::default();
    let hangs = queue.enter(ticket("hangs", 0, 9 * HOLDS));
    assert_eq!(queue.visit(hangs, 100, 1), Turn::Go);
    let next = queue.enter(ticket("next", 100, 60));
    assert_eq!(outlook(&queue, 100, 1)[0].starts_in, Some(HOLDS));
    // The computer was asleep, or its clock was put forward.
    let now = 100 + 5 * HOLDS;
    assert_eq!(queue.visit(next, now, 1), Turn::Wait);
    queue.give_way(hangs);
    let ahead = outlook(&queue, now, 1)[0].clone();
    assert_eq!((ahead.ahead, ahead.starts_in), (0, Some(0)));
    assert_eq!(queue.visit(next, now, 1), Turn::Go);
    // Nobody has ended it, and its files still need space.
    assert_eq!(queue.visit(hangs, now, 1), Turn::Go);
    assert_eq!(queue.claimed(next), Bytes::both(10));
    let third = queue.enter(ticket("third", now, 60));
    assert_eq!(queue.visit(third, now, 1), Turn::Wait);
    // Whoever has not started has nothing to give.
    queue.give_way(third);
    assert!(!queue.find(third).unwrap().gave_way);
}

#[test]
fn knows_who_does_the_same() {
    let mut queue = Queue::default();
    let first = queue.enter(ticket("test", 0, 60));
    let second = queue.enter(ticket("test", 5, 60));
    let other = queue.enter(ticket("lint", 5, 60));
    assert_eq!((queue.twins(second), queue.twins(other)), (1, 0));
    // None takes the place of another: each one reads the files when it runs.
    assert_eq!(queue.visit(first, 5, 1), Turn::Go);
    assert_eq!(queue.visit(second, 5, 1), Turn::Wait);
    queue.leave(first);
    assert_eq!((queue.twins(second), queue.twins(99)), (0, 0));
}

#[test]
fn nothing_starts_while_paused() {
    let mut queue = Queue::default();
    let running = queue.enter(ticket("running", 0, 60));
    assert_eq!(queue.visit(running, 0, 1), Turn::Go);
    let waiting = queue.enter(ticket("waiting", 0, 60));
    queue.paused = true;
    assert_eq!(queue.visit(running, 1, 1), Turn::Go);
    queue.leave(running);
    assert_eq!(queue.visit(waiting, 1, 1), Turn::Wait);
    assert_eq!(outlook(&queue, 1, 1)[0].starts_in, None);
    queue.paused = false;
    assert_eq!(queue.visit(waiting, 2, 1), Turn::Go);
}

#[test]
fn a_cancelled_one_hears_of_it() {
    let mut queue = Queue::default();
    let running = queue.enter(ticket("running", 0, 60));
    let waiting = queue.enter(ticket("waiting", 0, 60));
    assert_eq!(queue.visit(running, 0, 1), Turn::Go);
    assert!(queue.cancel(running) && queue.cancel(waiting));
    for id in [running, waiting] {
        assert_eq!(queue.visit(id, 1, 1), Turn::Cancelled);
    }
    // Its place is only free once it has really ended.
    let new = queue.enter(ticket("new", 0, 60));
    assert_eq!(queue.visit(new, 1, 1), Turn::Wait);
    queue.leave(running);
    assert_eq!(queue.visit(new, 1, 1), Turn::Go);
    assert!(!queue.cancel(99));
}

#[test]
fn says_how_long_it_will_take() {
    let mut queue = Queue::default();
    let running = queue.enter(ticket("running", 0, 300));
    assert_eq!(queue.visit(running, 0, 1), Turn::Go);
    let long = queue.enter(ticket("long", 0, 1200));
    let short = queue.enter(ticket("short", 0, 60));
    let of = |id, ahead, starts_in| Outlook {
        id,
        ahead,
        starts_in: Some(starts_in),
    };
    assert_eq!(
        outlook(&queue, 100, 1),
        [of(short, 1, 200), of(long, 2, 260)]
    );
    // Two at once: one of them can start now.
    assert_eq!(outlook(&queue, 100, 2), [of(short, 1, 0), of(long, 2, 60)]);
    // It takes longer than expected, and nobody knows how long.
    assert_eq!(outlook(&queue, 900, 1)[0], of(short, 1, 30));
}

#[test]
fn whoever_lacks_space_lets_the_others_go_first() {
    let mut queue = Queue::default();
    let large = queue.enter(ticket("large", 0, 60));
    let small = queue.enter(ticket("small", 5, 60));
    assert_eq!(queue.visit(large, 10, 1), Turn::Go);
    // What it claims does not stand in its own way.
    assert_eq!(queue.claimed(large), Bytes::default());
    assert_eq!(queue.claimed(small), Bytes::both(10));
    queue.step_back(large);
    assert_eq!(queue.claimed(small), Bytes::default());
    assert_eq!(queue.visit(large, 10, 1), Turn::Wait);
    let last = &outlook(&queue, 10, 1)[1];
    assert_eq!((last.id, last.ahead, last.starts_in), (large, 1, None));
    assert_eq!(queue.visit(small, 10, 1), Turn::Go);
    queue.leave(small);
    let new = queue.enter(ticket("new", 11, 60));
    queue.has_space(large);
    // It has waited the longest.
    assert_eq!(queue.visit(new, 12, 1), Turn::Wait);
    assert_eq!(queue.visit(large, 12, 1), Turn::Go);
}

#[test]
fn more_than_one_only_where_the_computer_can_carry_it() {
    let gb = 1_000_000_000;
    assert_eq!(places(0, 0, 32, Some(100 * gb)), 1);
    assert_eq!(places(3, 1, 32, Some(100 * gb)), 3);
    assert_eq!(places(3, 1, 8, Some(100 * gb)), 2);
    // Room for one more beside the one that runs.
    assert_eq!(places(3, 1, 32, Some(10 * gb)), 2);
    assert_eq!(places(3, 1, 32, Some(gb)), 1);
    assert_eq!(places(2, 0, 32, None), 2);
    // One always runs, however small the computer is.
    assert_eq!(places(2, 0, 2, Some(gb)), 1);
}

fn run(took: i64, end: End) -> Run {
    Run {
        at: 0,
        digest: "test".to_owned(),
        importance: Importance::Normal,
        waited: 0,
        took,
        end,
        wrote: None,
        state: Some("a1".to_owned()),
    }
}

#[test]
fn learns_from_earlier_runs() {
    assert_eq!(expected([].iter()), None);
    // It only ever broke off. The longest says most.
    let failed = [
        run(5, End::Failed),
        run(90, End::Failed),
        run(3, End::Failed),
    ];
    assert_eq!(expected(failed.iter()), Some(90));
    let stopped = [run(5, End::Cancelled), run(7200, End::TimedOut)];
    assert_eq!(expected(stopped.iter()), None);
    // The first build takes much longer than the others.
    let mut runs = vec![run(900, End::Passed), run(5, End::Failed)];
    runs.extend([40, 60, 50].map(|took| run(took, End::Passed)));
    assert_eq!(expected(runs.iter()), Some(60));
    runs.extend([20, 20, 20].map(|took| run(took, End::Passed)));
    assert_eq!(expected(runs.iter()), Some(20));
}

#[test]
fn a_result_counts_again_only_for_exactly_the_same() {
    let known = |runs: &[Run], state: &str, now| passed_before(runs.iter(), state, now).is_some();
    let mut runs = vec![run(60, End::Failed), run(60, End::Passed)];
    assert!(known(&runs, "a1", 100));
    assert!(!known(&runs, "b2", 100));
    // A day later, or with a clock that was put back.
    assert!(!known(&runs, "a1", 90_000));
    assert!(!known(&runs, "a1", 10));
    // Somebody broke it off. That says nothing.
    runs.push(run(5, End::Cancelled));
    assert!(known(&runs, "a1", 100));
    // It does not always pass.
    runs.push(run(60, End::Failed));
    assert!(!known(&runs, "a1", 100));
    // There were changes that nobody can compare any more.
    let mut changed = run(60, End::Passed);
    changed.state = None;
    assert!(!known(&[changed], "a1", 100));
}

#[test]
fn only_what_does_no_harm_is_run_again() {
    assert!(worth_repeating(End::NoSpace, Kind::Check));
    assert!(worth_repeating(End::Interrupted, Kind::Build));
    assert!(!worth_repeating(End::NoSpace, Kind::Other));
    for end in [End::Passed, End::Failed, End::Cancelled] {
        assert!(!worth_repeating(end, Kind::Check));
    }
}

#[test]
fn a_crash_is_not_an_interruption() {
    for (code, end) in [
        (0, End::Passed),
        (1, End::Failed),
        (101, End::Failed),
        (134, End::Failed),
        (137, End::Interrupted),
        (139, End::Failed),
        (143, End::Interrupted),
    ] {
        assert_eq!(End::of(code), end, "{code}");
    }
}
