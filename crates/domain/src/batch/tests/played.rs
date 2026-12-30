//! Any list, played to its end.

use std::collections::BTreeMap;

use super::super::order::{circle, shared};
use super::*;

/// The same numbers every time, so that a failure can be repeated.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        let next = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = next.wrapping_add(1);
        ((self.0 >> 33) as usize) % sides
    }
}

const PATHS: [&str; 7] = ["a", "a/b", "a/b/c", "b", "b/*.rs", "c", "."];

/// A list with any order and any files, in any sequence.
fn any_list(dice: &mut Dice) -> Batch {
    let count = 1 + dice.roll(MOST_ITEMS);
    let mut items = Vec::new();
    for id in 1..=count as u32 {
        let after: Vec<u32> = (1..id).filter(|_| dice.roll(4) == 0).collect();
        let files: Vec<&str> = (0..dice.roll(3)).map(|_| PATHS[dice.roll(7)]).collect();
        let mut item = item(id, &after, &files);
        item.chosen = dice.roll(6) > 0;
        items.push(item);
    }
    // The order of the list has nothing to do with the numbers.
    for at in (1..items.len()).rev() {
        items.swap(at, dice.roll(at + 1));
    }
    let mut one = batch(items);
    one.at_once = 1 + dice.roll(MOST_AT_ONCE as usize) as u32;
    one
}

/// A task goes one step further: it is ready, accepted, and then merged.
fn step(one: &mut Batch, known: &mut Known, id: u32, dice: &mut Dice) {
    let commit = format!("commit {id}");
    match known.tasks[&id] {
        State::Working => {
            known.tasks.insert(id, State::Ready);
        }
        State::Ready if dice.roll(3) == 0 => accept(one, known, id, None),
        State::Ready => accept(one, known, id, Some(&commit)),
        _ => {
            known.merged.insert(commit);
        }
    }
}

fn not_done(one: &Batch, known: &Known) -> Vec<u32> {
    let standings = one.standings(known);
    let tasks = known.tasks.keys().copied();
    tasks.filter(|id| standings[id] != Standing::Done).collect()
}

/// Whoever can go on does, nothing begins twice or too early, however many
/// are in between, and there are never more at once than allowed.
#[test]
fn every_list_comes_to_an_end() {
    let mut dice = Dice(20_261_230);
    for round in 0..5_000 {
        let mut one = any_list(&mut dice);
        // Nobody has begun yet, so this is all of it.
        let mut order = one.wanted();
        for behind in one.behind() {
            order.get_mut(&behind.item).unwrap().insert(behind.after);
        }
        assert_eq!(circle(&one.items), None);
        for id in order.keys() {
            assert!(!before(&order, *id).contains(id), "round {round}: {one:?}");
        }

        let mut known = Known::default();
        start(&mut one, None, &known);
        let mut begun = BTreeSet::new();
        for turn in 0.. {
            assert!(turn < 200, "round {round} does not end: {one:?}");
            for id in one.next(&known) {
                assert!(begun.insert(id), "round {round}: {id} begins twice");
                for before in before(&order, id) {
                    let standing = &one.standings(&known)[&before];
                    assert_eq!(*standing, Standing::Done, "round {round}: {id}");
                }
                begin(&mut one, &mut known, id, State::Working);
            }
            let states = known.tasks.values();
            let busy = states.filter(|state| state.is_active()).count();
            assert!(busy <= one.at_once as usize, "round {round}");
            let open = not_done(&one, &known);
            if open.is_empty() {
                break;
            }
            let id = open[dice.roll(open.len())];
            step(&mut one, &mut known, id, &mut dice);
        }
        assert_eq!(
            begun,
            chosen(&one),
            "round {round}: somebody waits for ever"
        );
    }
}

/// The user starts some by hand and switches to branches without a commit.
/// What goes by itself still has everything it builds on, and does not touch
/// the files of somebody who is not done.
#[test]
fn nobody_gets_in_the_way_of_a_user_who_does() {
    let mut dice = Dice(20_261_231);
    for round in 0..5_000 {
        let mut one = any_list(&mut dice);
        let wanted = one.wanted();
        let mut known = Known::default();
        start(&mut one, None, &known);
        let mut begun = BTreeSet::new();
        for turn in 0.. {
            assert!(turn < 400, "round {round} does not end: {one:?}");
            if turn < 40 && dice.roll(4) == 0 {
                let id = one.items[dice.roll(one.items.len())].id;
                if one.to_start(Some(id), &known).is_ok() {
                    start(&mut one, Some(id), &known);
                }
            }
            if turn < 40 && dice.roll(6) == 0 {
                known.merged.pop_first();
            }
            for id in one.next(&known) {
                assert!(begun.insert(id), "round {round}: {id} begins twice");
                let is_asked = one.courses[&id].asked;
                let needs = one.needs(id);
                let standings = one.standings(&known);
                for before in before(&wanted, id).into_iter().filter(|_| !is_asked) {
                    assert_eq!(standings[&before], Standing::Done, "round {round}: {id}");
                    let taken = one.courses[&before].taken.clone();
                    let commit = taken.and_then(|taken| taken.commit);
                    assert!(commit.is_none_or(|commit| needs.contains(&commit)));
                }
                for other in begun.iter().filter(|other| **other != id && !is_asked) {
                    let files = |id: u32| &one.item(id).unwrap().files;
                    let is_later = before(&wanted, *other).contains(&id);
                    let clash = shared(files(id), files(*other)).is_some() && !is_later;
                    let is_done = standings[other] == Standing::Done;
                    assert!(
                        !clash || is_done,
                        "round {round}: {id} and {other} in {one:?}"
                    );
                }
                begin(&mut one, &mut known, id, State::Working);
            }
            let open = not_done(&one, &known);
            if open.is_empty() && begun == chosen(&one) {
                break;
            }
            if !open.is_empty() {
                let id = open[dice.roll(open.len())];
                step(&mut one, &mut known, id, &mut dice);
            }
        }
    }
}

fn chosen(one: &Batch) -> BTreeSet<u32> {
    let chosen = one.items.iter().filter(|item| item.chosen);
    chosen.map(|item| item.id).collect()
}

/// All that come before, found in another way than the program does it.
fn before(order: &BTreeMap<u32, BTreeSet<u32>>, id: u32) -> BTreeSet<u32> {
    let mut found = order.get(&id).cloned().unwrap_or_default();
    loop {
        let more = found.iter().filter_map(|id| order.get(id)).flatten();
        let more: BTreeSet<u32> = more.copied().collect();
        let size = found.len();
        found.extend(more);
        if found.len() == size {
            return found;
        }
    }
}
