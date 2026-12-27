//! What only the user can do. Whoever works for somebody else reports there
//! first, so of its failures only those are in here that no agent can repair.

use serde::Serialize;

use super::items::Item;
use super::{Doing, Spell, State, Why};
use crate::work::End;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Wish {
    /// `text` is the question.
    Question {
        text: String,
    },
    Plan,
    Permission,
    /// The agent has asked in its own terminal, and may have the answer already.
    Unanswered {
        about: Box<Doing>,
    },
    /// `what` failed, and `cause` says why, as far as it is known.
    Failed {
        cause: Why,
        what: String,
    },
    /// Takes much longer than ever before.
    Long {
        what: String,
    },
    /// Changes the same as `with` in the same folder.
    Clash {
        with: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Need {
    pub who: String,
    pub from: i64,
    /// `None` if it still has to be done.
    pub to: Option<i64>,
    #[serde(flatten)]
    pub wish: Wish,
}

/// `has_chief`: it works for somebody. `is_open`: somebody can still go on
/// with it, or `None` if nobody can say. What failed in a conversation that was
/// closed waits for nobody. If that is not known, only what the user has to
/// repair in any case still counts, such as a quota that is used up.
pub fn needs(
    who: &str,
    has_chief: bool,
    is_open: Option<bool>,
    spells: &[Spell],
    items: &[Item],
    now: i64,
) -> Vec<Need> {
    let need = |from, to, wish| Need {
        who: who.to_owned(),
        from,
        to,
        wish,
    };
    let of_spell = |spell: &Spell| {
        let wish = match &spell.doing {
            Doing::Asks { text } => Wish::Question { text: text.clone() },
            Doing::Asked { text } if spell.state == State::YourTurn => {
                Wish::Question { text: text.clone() }
            }
            Doing::ShowsPlan if spell.state == State::YourTurn => Wish::Plan,
            Doing::WantsPermission => Wish::Permission,
            Doing::AskedYou { about } => Wish::Unanswered {
                about: about.clone(),
            },
            Doing::Broke { why, what } if !has_chief || why.is_for_user() => Wish::Failed {
                cause: *why,
                what: what.clone(),
            },
            _ => return None,
        };
        let counts = is_open.unwrap_or(match &spell.doing {
            Doing::Broke { why, .. } => why.is_for_user(),
            _ => false,
        });
        let is_over = spell.to.is_none() && spell.state == State::Failed && !counts;
        (!is_over).then(|| need(spell.from, spell.to, wish))
    };
    let of_item = |item: &Item| {
        let from = item.is_long_from.filter(|_| !has_chief)?;
        // Nobody knows when one ended that is only lost.
        let ends = match item.end {
            End::Running => now,
            _ => item.to?,
        };
        let wish = Wish::Long {
            what: item.name.clone(),
        };
        (from < ends).then(|| need(from, item.to, wish))
    };
    let mut found: Vec<Need> = spells.iter().filter_map(of_spell).collect();
    found.extend(items.iter().filter_map(of_item));
    found
}
