//! Who comes next: first by importance, then whoever has waited for very long,
//! then by the highest response ratio.
//!
//! The ratio is (time waited + time needed) / time needed. A short command gets
//! ahead quickly, and a long one does in the end: its ratio grows as long as it
//! waits, while everybody who has just come starts at 1. That is not enough if
//! short ones come faster than they can be done, so there is a limit.

use std::cmp::Ordering;

use serde::Serialize;

use super::{HOLDS, LONG_WAIT, Queue, Ticket};

pub(super) fn first<'a>(waiting: impl Iterator<Item = &'a Ticket>, now: i64) -> Option<&'a Ticket> {
    waiting.min_by(|one, other| compare(one, other, now))
}

fn compare(one: &Ticket, other: &Ticket, now: i64) -> Ordering {
    // The latest jump is the first. `None` is smaller than any time.
    let jump = other.jumped_at.cmp(&one.jumped_at);
    // The longest wait is the first, and again `None` is the smallest.
    let long = |ticket: &Ticket| Some(ticket.waited(now)).filter(|waited| *waited >= LONG_WAIT);
    jump.then(one.importance.cmp(&other.importance))
        .then_with(|| long(other).cmp(&long(one)))
        .then_with(|| ratio(other, one, now).cmp(&ratio(one, other, now)))
        .then(one.asked_at.cmp(&other.asked_at))
        .then(one.id.cmp(&other.id))
}

/// Both ratios times both lengths, so that nothing is rounded.
fn ratio(of: &Ticket, against: &Ticket, now: i64) -> i64 {
    (of.waited(now) + of.length()).saturating_mul(against.length())
}

/// What somebody who waits wants to know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outlook {
    pub id: u64,
    /// Those it waits for: the ones that run and the ones that come first.
    pub ahead: usize,
    /// Seconds, roughly. `None` while the line is paused, or if there is no
    /// room for its files.
    pub starts_in: Option<i64>,
    /// It has waited for so long that it goes before the others of the same
    /// importance.
    pub overdue: bool,
}

/// Plays through what will happen if nobody else comes and every command takes
/// as long as expected. In the order in which they will start.
pub fn outlook(queue: &Queue, now: i64, at_once: usize) -> Vec<Outlook> {
    // As if a paused line went on now.
    let mut line = queue.clone();
    line.pause(false, now);
    let running = line.tickets.iter().filter(|ticket| ticket.holds());
    let mut ends: Vec<i64> = running.map(|ticket| now + rest(ticket, now)).collect();
    let ready = line.tickets.iter().filter(|one| one.can_start());
    let mut waiting: Vec<&Ticket> = ready.collect();
    let before = ends.len();
    let mut at = now;
    let mut result = Vec::new();
    loop {
        while ends.len() >= at_once.max(1) {
            ends.sort_unstable();
            at = at.max(ends.remove(0));
        }
        let Some(next) = first(waiting.iter().copied(), at) else {
            break;
        };
        waiting.retain(|ticket| ticket.id != next.id);
        ends.push(at + next.length());
        result.push(Outlook {
            id: next.id,
            ahead: before + result.len(),
            starts_in: (!queue.paused).then_some(at - now),
            // Whoever has jumped is in front because of that.
            overdue: next.jumped_at.is_none() && next.waited(now) >= LONG_WAIT,
        });
    }
    let stuck = queue
        .tickets
        .iter()
        .filter(|one| one.waits() && one.lacks_space);
    let ahead = before + result.len();
    result.extend(stuck.enumerate().map(|(index, ticket)| Outlook {
        id: ticket.id,
        ahead: ahead + index,
        starts_in: None,
        overdue: false,
    }));
    result
}

/// Below this, two builds take longer side by side than one after the other.
const CORES_EACH: usize = 4;
const MEMORY_EACH: u64 = 8_000_000_000;

/// How many may run at once: one, or as many as the user wants and as the
/// computer can carry. `free_memory` is what is left beside those that run.
pub fn places(wanted: usize, running: usize, cores: usize, free_memory: Option<u64>) -> usize {
    let more = free_memory.map_or(usize::MAX, |free| (free / MEMORY_EACH) as usize);
    let most = (cores / CORES_EACH).min(running.saturating_add(more));
    wanted.min(most).max(1)
}

/// Until it ends or gives way. A command that takes longer than expected is not
/// "done in 0 seconds".
fn rest(ticket: &Ticket, now: i64) -> i64 {
    let past = now - ticket.started_at.unwrap_or(now);
    let length = ticket.length();
    let rest = (length - past).clamp((length / 10).max(5), length.max(5));
    rest.min((HOLDS - past).max(5))
}
