//! How the last turn of somebody came out, for a list in which everybody has
//! one line. It is the last spell of the desk and nothing else, so a list and
//! the desks never say different things.

use serde::Serialize;

use super::{Doing, Spell, State};

/// Seconds. Whatever has rested for longer waits for nobody any more. Otherwise
/// a list would be full of old things that look urgent.
const DAY: i64 = 24 * 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub state: State,
    /// Why it is in that state, for example the question or the steps that are left.
    pub doing: Doing,
    /// The user has something to do about it, and still can.
    pub waits: bool,
}

/// What is known of somebody apart from the spells.
#[derive(Debug, Clone, Copy)]
pub struct Reach {
    /// Whoever sent it gets its answer, not the user.
    pub is_helper: bool,
    /// As in [`super::needs::needs`].
    pub is_open: Option<bool>,
    /// Seconds since the last sign of it.
    pub quiet: i64,
}

/// `None` as long as it is at work.
pub fn outcome(spells: &[Spell], reach: Reach) -> Option<Outcome> {
    let (state, doing) = match spells.last() {
        Some(last) => (last.state, last.doing.clone()),
        // Its record has no sign of life with a time.
        None => (State::Unclear, Doing::CutOff),
    };
    let waits = match (state, &doing) {
        (State::Working | State::InLine, _) => return None,
        // It stands still in the middle of a step, for however long.
        (_, Doing::WantsPermission | Doing::AskedYou { .. }) => true,
        (State::YourTurn | State::Halted, doing) => {
            let can_go_on = reach.is_open != Some(false) && reach.quiet <= DAY;
            can_go_on && !reach.is_helper && *doing != Doing::Stopped
        }
        _ => false,
    };
    Some(Outcome {
        state,
        doing,
        waits,
    })
}
