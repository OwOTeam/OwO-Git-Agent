//! Which item comes before which: as the user wants it, and because two of
//! them would change the same files.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{Batch, Item};

/// An order that nobody has asked for. Both items change `path`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Behind {
    pub item: u32,
    pub after: u32,
    pub path: String,
}

/// For each item the ones that have to be done before.
pub(super) type Order = BTreeMap<u32, BTreeSet<u32>>;

impl Batch {
    /// Items that touch the same files and have no order yet, one behind the
    /// other. Only for what has not begun: the others do not wait any more.
    pub fn behind(&self) -> Vec<Behind> {
        let chosen = self.items.iter().filter(|item| item.chosen);
        let (begun, waiting): (Vec<&Item>, Vec<&Item>) =
            chosen.partition(|item| self.has_begun(item.id));
        let user = self.wanted();
        let mut order = user.clone();
        let mut found = Vec::new();
        for (at, later) in waiting.iter().enumerate() {
            // Whoever works comes first. That says nothing about those before
            // them, because the user may have started them by hand.
            let working = begun
                .iter()
                .filter_map(|earlier| meets(&user, later, earlier));
            found.extend(working);
            for earlier in &waiting[..at] {
                // Together with what was added before, so it never goes round.
                if let Some(behind) = meets(&order, later, earlier) {
                    order.entry(later.id).or_default().insert(earlier.id);
                    found.push(behind);
                }
            }
        }
        found
    }

    /// Also what the user has just started by hand: it waits for nobody.
    fn has_begun(&self, id: u32) -> bool {
        let course = self.courses.get(&id);
        course.is_some_and(|it| it.starting || it.asked || it.task.is_some())
    }

    /// The order of the user, without what comes from the files.
    pub(super) fn wanted(&self) -> Order {
        wanted(&self.items)
    }
}

/// Two items without an order that change the same files.
fn meets(order: &Order, later: &Item, earlier: &Item) -> Option<Behind> {
    if leads(order, later.id, earlier.id) || leads(order, earlier.id, later.id) {
        return None;
    }
    Some(Behind {
        item: later.id,
        after: earlier.id,
        path: shared(&later.files, &earlier.files)?,
    })
}

fn wanted(items: &[Item]) -> Order {
    let pairs = items.iter().map(|item| (item.id, &item.after));
    pairs
        .map(|(id, after)| (id, after.iter().copied().collect()))
        .collect()
}

/// Whether an item has to wait for another one, maybe with some in between.
fn leads(order: &Order, from: u32, to: u32) -> bool {
    let mut seen = BTreeSet::new();
    let mut open = vec![from];
    while let Some(id) = open.pop() {
        for next in order.get(&id).into_iter().flatten() {
            if *next == to {
                return true;
            }
            if seen.insert(*next) {
                open.push(*next);
            }
        }
    }
    false
}

/// All that come before an item, however many are in between.
pub(super) fn all_before(order: &Order, id: u32) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    let mut open = vec![id];
    while let Some(next) = open.pop() {
        for before in order.get(&next).into_iter().flatten() {
            if *before != id && found.insert(*before) {
                open.push(*before);
            }
        }
    }
    found
}

/// An item that waits for itself, if there is one.
pub(super) fn circle(items: &[Item]) -> Option<u32> {
    let order = wanted(items);
    let ids = items.iter().map(|item| item.id);
    ids.into_iter().find(|id| leads(&order, *id, *id))
}

/// Whoever waits for an item that is gone waits for what that one waited for.
pub(super) fn bridge(items: &mut [Item], gone: &BTreeMap<u32, Vec<u32>>) {
    for item in items {
        let mut after = Vec::new();
        let mut seen = BTreeSet::new();
        let mut open: Vec<u32> = item.after.iter().rev().copied().collect();
        while let Some(id) = open.pop() {
            let comes_back = id == item.id && !item.after.contains(&id);
            if !seen.insert(id) || comes_back {
                continue;
            }
            match gone.get(&id) {
                Some(before) => open.extend(before.iter().rev()),
                None => after.push(id),
            }
        }
        item.after = after;
    }
}

/// The path that two lists have in common: the same file, or a file in a folder
/// of the other list. Then it is the longer one, which says more.
pub(super) fn shared(one: &[String], other: &[String]) -> Option<String> {
    let pairs = one.iter().flat_map(|a| other.iter().map(move |b| (a, b)));
    for (a, b) in pairs {
        let (x, y) = (parts(a), parts(b));
        if x.iter().zip(&y).all(|(x, y)| x == y) {
            return Some(if x.len() >= y.len() { a } else { b }.clone());
        }
    }
    None
}

/// The folders on the way to a file. `src/*.ts` stands for all of `src`. On
/// some systems `Login.ts` and `login.ts` are one file, so they count as one.
fn parts(path: &str) -> Vec<String> {
    let parts = path.split(['/', '\\']);
    parts
        .take_while(|part| !part.contains(['*', '?', '[', '{']))
        .filter(|part| !part.is_empty() && *part != ".")
        .map(str::to_lowercase)
        .collect()
}
