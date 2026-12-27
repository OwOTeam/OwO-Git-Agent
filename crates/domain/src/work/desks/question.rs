//! Last words that ask the user something. An agent that has asked goes on only
//! with an answer, so this counts before whatever still runs beside it.

use super::{Doing, Mark, Seat, State};
use crate::work::presence::{DAY, Presence};
use crate::work::record::Closing;

/// `from` is when it came to rest, and `is_last` whether it still does. `None`
/// if nobody asks, or nobody can answer any more. What a helper asks is for the
/// one that sent it.
pub(super) fn asks_user(
    seat: &Seat,
    how: &Closing,
    from: i64,
    is_last: bool,
) -> Option<(State, Doing)> {
    let Closing::Said {
        question: Some(text),
    } = how
    else {
        return None;
    };
    let can_go_on = seat.presence.is_open(seat.played.actor.agent) != Some(false);
    // A permission is asked for in a window, and nothing else can be answered then.
    let has_time = seat.presence != Presence::Asks && seat.now - from <= DAY;
    let still_waits = can_go_on && has_time && seat.mark != Mark::Done;
    let is_for_user = !seat.is_helper && (still_waits || !is_last);
    is_for_user.then(|| (State::YourTurn, Doing::Asked { text: text.clone() }))
}
