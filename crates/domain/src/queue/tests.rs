use super::*;

mod order;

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
        counted: 0,
        counted_at: None,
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
    queue.pause(true, 0);
    assert_eq!(queue.visit(running, 1, 1), Turn::Go);
    queue.leave(running);
    assert_eq!(queue.visit(waiting, 1, 1), Turn::Wait);
    assert_eq!(outlook(&queue, 1, 1)[0].starts_in, None);
    queue.pause(false, 2);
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
