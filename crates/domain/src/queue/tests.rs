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
        commit: Some("a1".to_owned()),
        who: Who::Terminal,
        importance: Importance::Normal,
        asked_at,
        expected: (expected > 0).then_some(expected),
        jumped_at: None,
        called_at: None,
        started_at: None,
        process: None,
        stop: None,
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

/// Short ones come without end, as fast as they can be done.
#[test]
fn a_long_one_gets_its_turn_in_the_end() {
    let mut queue = Queue::default();
    queue.enter(ticket("long", 0, 20 * MINUTE));
    let mut now = 0;
    loop {
        queue.enter(ticket("short", now, 30));
        queue.enter(ticket("short", now, 30));
        now += 30;
        let name = next(&mut queue, now).unwrap();
        if name == "long" {
            break;
        }
        let ran = queue.tickets.iter().find(|one| one.runs()).unwrap().id;
        queue.leave(ran);
        assert!(now < 60 * MINUTE, "it waits for ever");
    }
    // Others really were first.
    assert!(now > 5 * MINUTE, "{now}");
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

#[test]
fn a_newer_commit_replaces_the_same_command() {
    let mut queue = Queue::default();
    let old = queue.enter(ticket("test", 0, 60));
    let mut elsewhere = ticket("test", 0, 60);
    elsewhere.folder = "/other".to_owned();
    let elsewhere = queue.enter(elsewhere);
    let different = queue.enter(ticket("lint", 0, 60));
    let mut newer = ticket("test", 100, 60);
    newer.commit = Some("b2".to_owned());
    let new = queue.enter(newer.clone());
    assert_eq!(queue.visit(old, 100, 1), Turn::Stop(Stop::Outdated));
    for id in [elsewhere, different, new] {
        assert_eq!(queue.find(id).unwrap().stop, None);
    }
    // It goes on waiting where the old one was.
    assert_eq!(queue.find(new).unwrap().asked_at, 0);
    // What already runs is not touched.
    assert_eq!(queue.visit(new, 100, 5), Turn::Go);
    newer.commit = Some("c3".to_owned());
    queue.enter(newer);
    assert_eq!(queue.find(new).unwrap().stop, None);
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
        assert_eq!(queue.visit(id, 1, 1), Turn::Stop(Stop::Cancelled));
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
fn learns_from_earlier_runs() {
    let run = |took, end| Run {
        at: 0,
        digest: String::new(),
        importance: Importance::Normal,
        waited: 0,
        took,
        end,
    };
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
