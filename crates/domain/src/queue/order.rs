//! Who comes next: first by importance, then by the highest response ratio.
//!
//! The ratio is (time waited + time needed) / time needed. A short command gets
//! ahead quickly, and a long one does in the end: its ratio grows as long as it
//! waits, while everybody who has just come starts at 1.

use std::cmp::Ordering;

use serde::Serialize;

use super::{Queue, Ticket};

pub(super) fn first<'a>(waiting: impl Iterator<Item = &'a Ticket>, now: i64) -> Option<&'a Ticket> {
    waiting.min_by(|one, other| compare(one, other, now))
}

fn compare(one: &Ticket, other: &Ticket, now: i64) -> Ordering {
    // The latest jump is the first. `None` is smaller than any time.
    let jump = other.jumped_at.cmp(&one.jumped_at);
    jump.then(one.importance.cmp(&other.importance))
        .then_with(|| ratio(other, one, now).cmp(&ratio(one, other, now)))
        .then(one.asked_at.cmp(&other.asked_at))
        .then(one.id.cmp(&other.id))
}

/// Both ratios times both lengths, so that nothing is rounded.
fn ratio(of: &Ticket, against: &Ticket, now: i64) -> i64 {
    // The clock can be put back meanwhile.
    let waited = (now - of.asked_at).max(0);
    (waited + of.length()).saturating_mul(against.length())
}

/// What somebody who waits wants to know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outlook {
    pub id: u64,
    /// Those that run and those that come first.
    pub ahead: usize,
    /// Seconds, roughly. `None` while the line is paused.
    pub starts_in: Option<i64>,
}

/// Plays through what will happen if nobody else comes and every command takes
/// as long as expected. In the order in which they will start.
pub fn outlook(queue: &Queue, now: i64, at_once: usize) -> Vec<Outlook> {
    let running = queue.tickets.iter().filter(|ticket| ticket.runs());
    let mut ends: Vec<i64> = running.map(|ticket| now + rest(ticket, now)).collect();
    let mut waiting: Vec<&Ticket> = queue.tickets.iter().filter(|one| one.waits()).collect();
    let before = ends.len();
    let mut at = now;
    let mut result = Vec::new();
    loop {
        while ends.len() >= at_once.max(1) {
            ends.sort_unstable();
            at = at.max(ends.remove(0));
        }
        let Some(next) = first(waiting.iter().copied(), at) else {
            return result;
        };
        waiting.retain(|ticket| ticket.id != next.id);
        ends.push(at + next.length());
        result.push(Outlook {
            id: next.id,
            ahead: before + result.len(),
            starts_in: (!queue.paused).then_some(at - now),
        });
    }
}

/// A command that takes longer than expected is not "done in 0 seconds".
fn rest(ticket: &Ticket, now: i64) -> i64 {
    let past = now - ticket.started_at.unwrap_or(now);
    let length = ticket.length();
    (length - past).clamp((length / 10).max(5), length.max(5))
}
