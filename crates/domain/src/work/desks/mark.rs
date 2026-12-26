//! What the marks in front of a title add to the records: once the agent has
//! said its last words, whether the work is over. Without a mark, the records
//! decide alone, because most people never write one.

use super::{Doing, State};
use crate::board::{Stage, title};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mark {
    /// Without a mark, or with one that says nothing about it, as in `[backend]`.
    #[default]
    None,
    /// Something is still to be done, as in `[WIP]`, `[waiting]` or `[paused]`.
    GoesOn,
    /// As in `[done]`.
    Done,
}

impl Mark {
    pub fn of(text: &str) -> Mark {
        match title::read(text).state {
            Some((Stage::Done, _)) => Mark::Done,
            Some((Stage::Doing | Stage::Planned, _)) => Mark::GoesOn,
            _ => Mark::None,
        }
    }

    /// After last words, with the steps still open on its own list.
    pub(super) fn at_rest(self, left: usize) -> (State, Doing) {
        match self {
            _ if self != Mark::Done && left > 0 => (State::Halted, Doing::Left { steps: left }),
            Mark::GoesOn => (State::Halted, Doing::Unfinished),
            Mark::None | Mark::Done => (State::Done, Doing::Finished),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_says_whether_the_work_is_over() {
        for (title, mark) in [
            ("Sort the list", Mark::None),
            ("[backend] Sort the list", Mark::None),
            ("[review] Sort the list", Mark::None),
            ("[WIP-backend] Sort the list", Mark::GoesOn),
            ("【waiting】Sort the list", Mark::GoesOn),
            ("[paused-undone] Sort the list", Mark::GoesOn),
            ("[TODO] Sort the list", Mark::GoesOn),
            ("[done-backend] Sort the list", Mark::Done),
        ] {
            assert_eq!(Mark::of(title), mark, "{title}");
        }
    }
}
