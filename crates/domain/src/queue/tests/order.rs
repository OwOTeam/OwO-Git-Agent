//! Who comes next, and when.

use super::*;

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

/// Short ones come faster than they can be done, and each of them is ahead soon.
#[test]
fn nobody_waits_for_ever() {
    const SHORT: i64 = 5 * MINUTE;
    let mut queue = Queue::default();
    queue.enter(ticket("long", 0, 60 * MINUTE));
    let mut now = 0;
    loop {
        for _ in 0..3 {
            queue.enter(ticket("short", now, SHORT));
        }
        if now > 0 && next(&mut queue, now).unwrap() == "long" {
            break;
        }
        let ran = queue.tickets.iter().find(|one| one.runs());
        if let Some(id) = ran.map(|one| one.id) {
            queue.leave(id);
        }
        now += SHORT;
        assert!(now <= LONG_WAIT, "it waits for ever");
    }
    // Without the limit, it would still not have its turn.
    assert_eq!(now, LONG_WAIT);
}

#[test]
fn two_hours_put_it_before_others_as_important() {
    let mut queue = Queue::default();
    let mut enter = |name, asked_at, expected, importance| {
        let mut one = ticket(name, asked_at, expected);
        one.importance = importance;
        queue.enter(one)
    };
    enter("long", 0, 60 * MINUTE, Importance::Normal);
    enter("longer", 5, 90 * MINUTE, Importance::Normal);
    let short = enter("short", LONG_WAIT - 10 * MINUTE, 30, Importance::Normal);
    enter("later", -HOLDS, 30, Importance::Later);
    // One second less is not enough.
    assert_eq!(next(&mut queue.clone(), LONG_WAIT - 1).unwrap(), "short");
    let now = LONG_WAIT + 10;
    let all = ["long", "longer", "short", "later"];
    assert_eq!(order(&mut queue.clone(), now), all);

    // What is more important still goes first, and so does what the user wants.
    let mut blocking = ticket("blocking", now, 60 * MINUTE);
    blocking.importance = Importance::Blocking;
    queue.enter(blocking);
    assert!(queue.jump(short, now));
    let all = ["short", "blocking", "long", "longer", "later"];
    assert_eq!(order(&mut queue.clone(), now), all);
    let reasons: Vec<bool> = outlook(&queue, now, 1)
        .iter()
        .map(|one| one.overdue)
        .collect();
    assert_eq!(reasons, [false, false, true, true, true]);
}

/// Whoever runs is not interrupted, and others see when it will be its turn.
#[test]
fn foresees_who_will_have_waited_for_two_hours() {
    let mut queue = Queue::default();
    let running = queue.enter(ticket("running", 0, 30 * MINUTE));
    let start = LONG_WAIT - 20 * MINUTE;
    assert_eq!(queue.visit(running, start, 1), Turn::Go);
    let long = queue.enter(ticket("long", 0, 60 * MINUTE));
    let short = queue.enter(ticket("short", start, 30));
    let expected = [(long, 30 * MINUTE), (short, 90 * MINUTE)];
    let seen = outlook(&queue, start, 1);
    let seen: Vec<_> = seen
        .iter()
        .map(|one| (one.id, one.starts_in.unwrap()))
        .collect();
    assert_eq!(seen, expected);
    // It is not the reason yet.
    assert!(!outlook(&queue, start, 1)[0].overdue);
    assert!(outlook(&queue, LONG_WAIT, 1)[0].overdue);
    assert_eq!(queue.visit(long, LONG_WAIT, 1), Turn::Wait);
}

/// Nobody has been let ahead in that time.
#[test]
fn a_pause_is_no_waiting() {
    let mut queue = Queue::default();
    let long = queue.enter(ticket("long", 0, 60 * MINUTE));
    queue.pause(true, 10 * MINUTE);
    let short = queue.enter(ticket("short", 20 * MINUTE, 30));
    let morning = 10 * HOLDS;
    let first = |queue: &Queue, now| {
        let first = outlook(queue, now, 1)[0].clone();
        (first.id, first.overdue)
    };
    assert_eq!(first(&queue, morning), (long, false));
    // The number of places is changed meanwhile.
    queue.pause(true, morning);
    queue.pause(false, morning);
    assert_eq!(first(&queue, morning), (long, false));
    assert_eq!(first(&queue, morning + MINUTE), (short, false));
    // The ten minutes before the pause are not lost.
    let rest = LONG_WAIT - 10 * MINUTE;
    assert_eq!(first(&queue, morning + rest - 1), (short, false));
    assert_eq!(first(&queue, morning + rest), (long, true));
}

/// The computer slept, or its clock was changed. Only the program that waits
/// can tell.
#[test]
fn the_program_that_waits_knows_better_than_the_clock() {
    let mut queue = Queue::default();
    let one = queue.enter(ticket("one", 0, 60 * MINUTE));
    let overdue = |queue: &Queue, now| outlook(queue, now, 1)[0].overdue;
    // A little is always lost, and nothing is written for that.
    let before = queue.clone();
    queue.count(one, 95, 100);
    assert_eq!(queue, before);
    let morning = 5 * HOLDS;
    assert!(overdue(&queue, morning));
    queue.count(one, 10 * MINUTE, morning);
    assert!(!overdue(&queue, morning));
    let due = morning + LONG_WAIT - 10 * MINUTE;
    assert!(!overdue(&queue, due - 1) && overdue(&queue, due));
    // The clock is put back by hours, and the time goes on.
    queue.count(one, LONG_WAIT, 100);
    assert!(overdue(&queue, 100));
}

/// It really waits: the others go first until there is room.
#[test]
fn waiting_for_space_counts() {
    let mut queue = Queue::default();
    let large = queue.enter(ticket("large", 0, 60 * MINUTE));
    assert_eq!(queue.visit(large, 0, 1), Turn::Go);
    queue.step_back(large);
    let small = queue.enter(ticket("small", MINUTE, 30));
    // It is not in front as long as it cannot start.
    let seen = outlook(&queue, LONG_WAIT, 1);
    assert_eq!((seen[0].id, seen[1].overdue), (small, false));
    queue.has_space(large);
    let seen = outlook(&queue, LONG_WAIT, 1);
    assert_eq!((seen[0].id, seen[0].overdue), (large, true));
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
        overdue: false,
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
