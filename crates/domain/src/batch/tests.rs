mod played;

use std::collections::BTreeSet;

use super::*;
use crate::task::State;

fn item(id: u32, after: &[u32], files: &[&str]) -> Item {
    Item {
        id,
        title: format!("item {id}"),
        what: String::new(),
        done_when: String::new(),
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        after: after.to_vec(),
        difficulty: None,
        who: Assignee {
            agent: Agent::Codex,
            route: None,
            model: None,
        },
        why: String::new(),
        check: None,
        chosen: true,
    }
}

fn draft(items: Vec<Item>) -> Draft {
    Draft {
        title: String::new(),
        request: String::new(),
        permission: Permission::Auto,
        push: false,
        at_once: 3,
        items,
    }
}

fn batch(items: Vec<Item>) -> Batch {
    draft(items).into_batch("a".into(), "now".into()).unwrap()
}

fn refusal(items: Vec<Item>) -> (&'static str, String) {
    let refusal = draft(items)
        .into_batch("a".into(), "now".into())
        .unwrap_err();
    (refusal.code, refusal.about)
}

fn start(batch: &mut Batch, one: Option<u32>, known: &Known) {
    let ids = batch.to_start(one, known).unwrap();
    let fixed = ids.into_iter().map(|id| (id, Ok(Fixed::default())));
    let fixed = fixed.collect();
    batch.release(one, fixed);
}

/// As the engine does it: written down first, then there is a task.
fn begin(batch: &mut Batch, known: &mut Known, id: u32, state: State) {
    let course = batch.course(id);
    course.task = Some(format!("task {id}"));
    course.asked = false;
    known.tasks.insert(id, state);
}

fn accept(batch: &mut Batch, known: &mut Known, id: u32, commit: Option<&str>) {
    let commit = commit.map(str::to_owned);
    batch.course(id).taken = Some(Taken { commit });
    known.tasks.insert(id, State::Accepted);
}

#[test]
fn an_order_leads_nowhere_but_forward() {
    assert_eq!(
        refusal(vec![item(1, &[2], &[]), item(2, &[1], &[])]),
        ("batch_circle", "item 1".to_owned())
    );
    assert_eq!(refusal(vec![item(1, &[1], &[])]).0, "batch_circle");
    assert_eq!(refusal(vec![item(1, &[7], &[])]).1, "after");
    assert_eq!(refusal(vec![item(1, &[], &[]), item(1, &[], &[])]).1, "id");
    assert_eq!(refusal(vec![]).1, "items");
    let many = (1..=9).map(|id| item(id, &[], &[])).collect();
    assert_eq!(refusal(many).1, "items");
    for path in ["/etc/passwd", "../other", "C:\\x", "a/../../b"] {
        assert_eq!(refusal(vec![item(1, &[], &[path])]).1, "files", "{path}");
    }
}

#[test]
fn nobody_may_do_everything_without_being_asked() {
    for permission in [Permission::Full, Permission::Plan] {
        let draft = Draft {
            permission,
            ..draft(vec![item(1, &[], &[])])
        };
        let refusal = draft.into_batch("a".into(), "now".into()).unwrap_err();
        assert_eq!(refusal.about, "permission");
    }
}

#[test]
fn who_waits_for_a_dropped_item_waits_for_what_that_one_waited_for() {
    let mut second = item(2, &[1], &[]);
    second.chosen = false;
    let mut left = batch(vec![item(1, &[], &[]), second, item(3, &[2], &[])]);
    assert_eq!(left.item(3).unwrap().after, [1]);
    // The same if it is taken out of the list, whatever the order is then.
    let next = draft(vec![item(3, &[1], &[]), item(4, &[3], &[])]);
    left.revise(next, &Known::default(), "later".into())
        .unwrap();
    assert_eq!(left.item(3).unwrap().after, Vec::<u32>::new());
    assert_eq!(left.item(4).unwrap().after, [3]);
    assert_eq!(left.version, 2);
}

#[test]
fn the_same_files_make_an_order_that_can_be_told_apart() {
    let one = batch(vec![
        item(1, &[], &["src/login.ts", "README.md"]),
        item(2, &[], &["src/"]),
        item(3, &[], &["docs/a.md"]),
        item(4, &[2], &["./src/Login.ts"]),
        item(5, &[], &["docs/*.md"]),
    ]);
    let found: Vec<(u32, u32, String)> = one
        .behind()
        .into_iter()
        .map(|behind| (behind.item, behind.after, behind.path))
        .collect();
    // 4 comes after 1 already, by way of 2.
    assert_eq!(
        found,
        [
            (2, 1, "src/login.ts".to_owned()),
            (5, 3, "docs/a.md".to_owned())
        ]
    );
    assert_eq!(one.item(2).unwrap().after, Vec::<u32>::new());
    let apart = batch(vec![item(1, &[], &["src/a"]), item(2, &[], &["src/ab"])]);
    assert!(apart.behind().is_empty());
}

#[test]
fn what_works_already_does_not_wait_for_the_list() {
    let mut one = batch(vec![item(1, &[], &["a"]), item(2, &[], &["a"])]);
    let mut known = Known::default();
    begin(&mut one, &mut known, 2, State::Working);
    start(&mut one, None, &known);
    assert_eq!(one.standings(&known)[&1], Standing::Waits { on: vec![2] });
    // It has to be there when the first one begins. Asked too late, nobody
    // could tell any more.
    accept(&mut one, &mut known, 2, Some("c2"));
    assert_eq!(one.needs(1), ["c2"]);
    one.course(1).starting = true;
    assert!(one.needs(1).is_empty() && one.behind().is_empty());
}

#[test]
fn accepted_is_not_done_before_the_project_has_it() {
    let mut one = batch(vec![item(1, &[], &[]), item(2, &[1], &[])]);
    let mut known = Known::default();
    assert_eq!(one.standings(&known)[&2], Standing::Open);
    assert!(one.next(&known).is_empty());
    start(&mut one, None, &known);
    assert_eq!(one.next(&known), [1]);
    begin(&mut one, &mut known, 1, State::Ready);
    assert_eq!(one.standings(&known)[&2], Standing::Waits { on: vec![1] });
    accept(&mut one, &mut known, 1, Some("c1"));
    let standings = one.standings(&known);
    assert_eq!(standings[&1], Standing::Taken);
    assert_eq!(standings[&2], Standing::Merge { on: vec![1] });
    assert!(one.next(&known).is_empty());
    known.merged.insert("c1".to_owned());
    assert_eq!(one.next(&known), [2]);
    assert_eq!(one.needs(2), ["c1"]);
    // Taken off the list of tasks, and still done.
    known.tasks.remove(&1);
    assert_eq!(one.standings(&known)[&1], Standing::Done);
    // Without changes, there is nothing to wait for.
    known.merged.clear();
    one.course(1).taken = Some(Taken { commit: None });
    assert_eq!(one.next(&known), [2]);
    // Nobody knows which commit it was.
    one.course(1).taken = None;
    known.tasks.insert(1, State::Accepted);
    assert_eq!(one.standings(&known)[&2], Standing::Merge { on: vec![1] });
    // The user can start it all the same.
    start(&mut one, Some(2), &known);
    assert_eq!(one.next(&known), [2]);
}

#[test]
fn nothing_follows_what_went_wrong() {
    for (state, how) in [
        (Some(State::Failed), End::Failed),
        (Some(State::Stopped), End::Stopped),
        (Some(State::Discarded), End::Discarded),
        (None, End::Removed),
    ] {
        let mut one = batch(vec![item(1, &[], &[]), item(2, &[1], &[])]);
        let mut known = Known::default();
        start(&mut one, None, &known);
        begin(&mut one, &mut known, 1, State::Working);
        match state {
            Some(state) => known.tasks.insert(1, state),
            None => known.tasks.remove(&1),
        };
        let why = Why::Before { item: 1, how };
        assert_eq!(one.standings(&known)[&2], Standing::Held { why });
        assert!(one.next(&known).is_empty());
        let is_over = matches!(how, End::Discarded | End::Removed);
        let again = one.to_start(Some(1), &known);
        assert_eq!(again.is_ok(), is_over, "{how:?}");
    }
}

#[test]
fn a_stop_and_a_restart_leave_the_rest_to_the_user() {
    let known = Known::default();
    let mut one = batch(vec![item(1, &[], &[]), item(2, &[], &[])]);
    start(&mut one, None, &known);
    one.course(1).starting = true;
    let mut stopped = one.clone();
    stopped.halt();
    assert_eq!(stopped.standings(&known)[&1], Standing::Working);
    let why = Why::Stopped;
    assert_eq!(stopped.standings(&known)[&2], Standing::Held { why });
    assert!(stopped.next(&known).is_empty());

    assert!(one.interrupt());
    assert!(!one.interrupt());
    assert!(one.next(&known).is_empty());
    let standings = one.standings(&known);
    let Standing::Held {
        why: Why::Problem { code, .. },
    } = &standings[&1]
    else {
        panic!("{standings:?}");
    };
    assert_eq!(code, "batch_start_unknown");
    let why = Why::Interrupted;
    assert_eq!(standings[&2], Standing::Held { why });
    // Only by itself, after a look at the list of tasks.
    start(&mut one, None, &known);
    assert_eq!(one.next(&known), [2]);
    let mut other = one.items.clone();
    other[0].what = "in other words".to_owned();
    one.revise(draft(other), &known, "later".into()).unwrap();
    assert_eq!(one.to_start(None, &known).unwrap(), [2]);
    start(&mut one, Some(1), &known);
    assert_eq!(one.next(&known), [1, 2]);
}

#[test]
fn an_order_reaches_over_what_was_done_by_hand() {
    let mut one = batch(vec![
        item(1, &[], &[]),
        item(2, &[1], &[]),
        item(3, &[2], &[]),
    ]);
    let mut known = Known::default();
    start(&mut one, None, &known);
    // While nobody has begun, each one stands for those before it.
    assert_eq!(one.standings(&known)[&3], Standing::Waits { on: vec![2] });
    begin(&mut one, &mut known, 1, State::Working);
    begin(&mut one, &mut known, 2, State::Ready);
    accept(&mut one, &mut known, 2, Some("c2"));
    known.merged.insert("c2".to_owned());
    assert_eq!(one.standings(&known)[&3], Standing::Waits { on: vec![1] });
    accept(&mut one, &mut known, 1, Some("c1"));
    assert_eq!(one.standings(&known)[&3], Standing::Merge { on: vec![1] });
    known.merged.insert("c1".to_owned());
    assert_eq!(one.next(&known), [3]);
    assert_eq!(one.needs(3), ["c1", "c2"]);
    // The second one has changed nothing, and HEAD is without the first.
    one.course(2).taken = Some(Taken { commit: None });
    known.merged.clear();
    assert_eq!(one.standings(&known)[&2], Standing::Done);
    assert_eq!(one.standings(&known)[&3], Standing::Merge { on: vec![1] });
}

#[test]
fn only_what_goes_by_itself_waits_for_the_project() {
    let mut one = batch(vec![item(1, &[], &[]), item(2, &[1], &[])]);
    let by = Obstacle::TaskBranch;
    let known = Known {
        obstacle: Some(by),
        ..Known::default()
    };
    start(&mut one, None, &known);
    assert_eq!(one.standings(&known)[&1], Standing::Paused { by });
    assert_eq!(one.standings(&known)[&2], Standing::Waits { on: vec![1] });
    assert!(one.next(&known).is_empty() && one.can_follow());
    start(&mut one, Some(2), &known);
    assert_eq!(one.next(&known), [2]);
}

#[test]
fn a_change_after_the_start_needs_another_one() {
    let mut known = Known::default();
    let items = || vec![item(1, &[], &[]), item(2, &[], &[]), item(3, &[], &[])];
    let mut one = batch(items());
    start(&mut one, None, &known);
    begin(&mut one, &mut known, 1, State::Working);
    let mut changed = items();
    changed[1].what = "something else".to_owned();
    changed.reverse();
    one.revise(draft(changed), &known, "later".into()).unwrap();
    assert_eq!(one.standings(&known)[&2], Standing::Open);
    assert_eq!(one.next(&known), [3]);
    // What has a task stays.
    let mut other = items();
    other[0].title = "new".to_owned();
    for wrong in [other, vec![item(2, &[], &[])]] {
        let refused = one.revise(draft(wrong), &known, "later".into());
        assert_eq!(refused.unwrap_err().code, "batch_item_begun");
    }
    let more = Draft {
        push: true,
        ..draft(items())
    };
    one.revise(more, &known, "later".into()).unwrap();
    assert!(one.next(&known).is_empty());
}

#[test]
fn a_suggested_command_counts_once_it_was_seen() {
    let with = |command: &str, suggested, seen| {
        let mut item = item(1, &[], &[]);
        item.check = Some(Proof {
            command: command.to_owned(),
            rounds: 1,
            suggested,
            seen,
        });
        vec![item]
    };
    let known = Known::default();
    let mut one = batch(with("npm test", true, true));
    let none = BTreeSet::new();
    let refused = one.see_checks(&none, &[1]).unwrap_err();
    assert_eq!(refused.code, "batch_check_unseen");
    // Neither a lie about it nor a changed command helps.
    one.revise(draft(with("npm test", false, true)), &known, "".into())
        .unwrap();
    assert!(one.see_checks(&none, &[1]).is_err());
    one.see_checks(&BTreeSet::from([1]), &[1]).unwrap();
    one.see_checks(&none, &[1]).unwrap();
    one.revise(draft(with("rm -r x", true, true)), &known, "".into())
        .unwrap();
    assert!(one.see_checks(&none, &[1]).is_err());
    // What the user has typed needs no second look.
    one.revise(draft(with("make", false, false)), &known, "".into())
        .unwrap();
    one.see_checks(&none, &[1]).unwrap();
}

#[test]
fn the_agent_hears_only_about_its_part() {
    let mut one = item(1, &[], &["src/a.rs", "docs"]);
    one.what = "Do it.".to_owned();
    one.done_when = "It works.".to_owned();
    one.why = "cheap".to_owned();
    let words = one.words();
    assert!(words.starts_with("item 1\n\nDo it.\n\nIt is done when:\nIt works."));
    assert!(words.contains("- src/a.rs\n- docs"));
    assert!(!words.contains("cheap"));
}
