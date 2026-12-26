//! What goes on beside an actor, with its times ready for comparing.

use super::Seat;
use super::items::is_service;
use crate::time::seconds;
use crate::work::Act;

/// Something that goes on beside it and will end. Every rest looks at all of
/// them, so their times are read only once.
pub struct Beside<'a> {
    pub act: &'a Act,
    pub from: Option<i64>,
    pub to: Option<i64>,
}

pub fn beside<'a>(seat: &Seat<'a>) -> Vec<Beside<'a>> {
    let acts = seat.played.acts.iter();
    let acts = acts.filter(|act| act.what.is_beside() && !is_service(&act.what));
    let beside = acts.map(|act| Beside {
        act,
        from: seconds(&act.from),
        to: act.to.as_deref().and_then(seconds),
    });
    beside.collect()
}

/// When one of them ended, or something had its turn in the line, in order.
pub fn changes(seat: &Seat, beside: &[Beside]) -> Vec<i64> {
    let ends = beside.iter().filter_map(|one| one.to);
    let turns = seat.stays.values().filter_map(|stay| stay.to);
    let mut changes: Vec<i64> = ends.chain(turns).collect();
    changes.sort_unstable();
    changes.dedup();
    changes
}
