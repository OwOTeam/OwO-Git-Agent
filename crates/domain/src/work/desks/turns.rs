//! When an agent worked on a request, and how it came to rest.

use super::Seat;
use crate::time::seconds;
use crate::work::record::{Closing, Ending};
use crate::work::{Act, End};

/// From the first sign of life after a rest to the next rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn<'a> {
    pub from: i64,
    /// `None` if it has not come to rest.
    pub to: Option<(i64, Closing)>,
    /// What it did meanwhile, in the order of time.
    pub acts: Vec<&'a Act>,
}

pub fn turns<'a>(seat: &Seat<'a>) -> Vec<Turn<'a>> {
    let played = seat.played;
    let mut turns: Vec<Turn> = Vec::new();
    let mut endings = played.endings.iter().peekable();
    for act in &played.acts {
        // An end at the same moment belongs to what was said just then.
        while let Some(ending) = endings.next_if(|ending| ending.at < act.from) {
            close(&mut turns, ending);
        }
        let Some(from) = seconds(&act.from) else {
            continue;
        };
        match turns.last_mut().filter(|turn| turn.to.is_none()) {
            Some(open) => open.acts.push(act),
            None => turns.push(Turn {
                from,
                to: None,
                acts: vec![act],
            }),
        }
    }
    for ending in endings {
        close(&mut turns, ending);
    }
    if let Some(call) = seat.call {
        returned(&mut turns, call);
    }
    turns
}

fn close(turns: &mut [Turn], ending: &Ending) {
    let (Some(last), Some(at)) = (turns.last_mut(), seconds(&ending.at)) else {
        return;
    };
    let counts = match (&last.to, &ending.how) {
        (None, _) | (_, Closing::Broke(_)) => true,
        // One answer can fill several lines, and all of them say that it ends.
        (Some((_, Closing::Said { .. })), Closing::Said { .. }) => true,
        _ => false,
    };
    if counts {
        last.to = Some((at, ending.how.clone()));
    }
}

/// The call of a helper knows best how it ended. Whoever sends it a message
/// later makes it go on, and of that the call says nothing.
fn returned(turns: &mut [Turn], call: &Act) {
    let Some(last) = turns.last_mut() else { return };
    let at = call.to.as_deref().and_then(seconds);
    let at = at.filter(|at| *at >= last.from);
    let how = match call.end {
        End::Done | End::Failed if last.to.is_none() => Closing::Said { question: None },
        End::Stopped => Closing::Stopped,
        _ => return,
    };
    if let Some(at) = at {
        last.to = Some((at, how));
    }
}
