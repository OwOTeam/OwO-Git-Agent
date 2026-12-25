//! What the hooks of agents add to the records (ADR-0060): only the present.
//! They are faster, and they know that somebody was asked for a permission. The
//! records know the rest, so once they have caught up, they count again.

use super::{Doing, Spell, State};
use crate::board::Agent;
use crate::follow::{Deed, Now, Reason, Seen, Who};
use crate::work::presence::Presence;

use super::Why;

/// Seconds. The records round down, and the two clocks are read one after the
/// other.
const SLACK: i64 = 2;
/// Seconds. An agent that was closed by force says nothing any more. Whoever has
/// said something this recently is still there, whatever its files say.
const ALIVE: i64 = 10;

impl Who {
    /// Whether this is the one with that id in the records. A helper of Claude
    /// Code is named after its conversation there, one of Codex is not.
    pub fn is_at(&self, agent: Agent, id: &str) -> bool {
        let Some(helper) = self.helper.as_deref() else {
            return self.agent == agent && self.talk == id;
        };
        let name = helper.strip_prefix("agent-").unwrap_or(helper);
        let rest = id.strip_prefix(&self.talk[..]);
        let is_below = rest.and_then(|rest| rest.strip_prefix(':')) == Some(name);
        self.agent == agent && (is_below || helper == id)
    }
}

/// Brings the last spell up to this moment. `latest` is the last sign in the
/// records. Returns whether the desk is followed right now.
pub fn follow(
    spells: &mut Vec<Spell>,
    seen: &Seen,
    latest: i64,
    presence: Presence,
    now: i64,
) -> bool {
    let is_gone = presence == Presence::Quiet && now - seen.heard > ALIVE;
    if is_gone || seen.now == Now::Unclear {
        return false;
    }
    // A message can be lost, and not everything has one.
    if latest > seen.heard + SLACK {
        return true;
    }
    let last = spells.last();
    let knows_end = last.is_some_and(is_rest);
    let (state, doing) = match &seen.now {
        Now::Thinks => (State::Working, Doing::Thinks),
        Now::Does { deed } => (State::Working, doing(deed)),
        Now::Asks { deed } => (State::YourTurn, asks(deed)),
        // How it ended is told better by the records, and only they know when
        // something in the background is over.
        _ if knows_end => return true,
        Now::Rests { background: 0 } => (State::Done, Doing::Finished),
        Now::Rests { background } => {
            let (note, category, count) = (String::new(), None, *background);
            let waits = Doing::WaitsFor {
                note,
                category,
                count,
            };
            (State::Working, waits)
        }
        Now::Stopped => (State::Halted, Doing::Stopped),
        Now::Broke { why } => {
            let (why, what) = (cause(*why), String::new());
            (State::Failed, Doing::Broke { why, what })
        }
        Now::Unclear => return false,
    };
    // The records have the words of the agent for the same step.
    if !last.is_some_and(|last| !is_rest(last) && is_same(&last.doing, &doing)) {
        put(spells, seen.since, state, doing);
    }
    true
}

/// It has said its words, and the records know it.
fn is_rest(spell: &Spell) -> bool {
    let waits = matches!(spell.doing, Doing::WaitsFor { .. } | Doing::Watches { .. });
    waits
        || !matches!(
            spell.state,
            State::Working | State::InLine | State::YourTurn
        )
}

fn is_same(known: &Doing, new: &Doing) -> bool {
    match (known, new) {
        (
            Doing::Runs { category: a, .. } | Doing::Queues { category: a, .. },
            Doing::Runs { category: b, .. },
        ) => a == b,
        (Doing::HandsOut { .. }, Doing::HandsOut { .. })
        | (Doing::Tells { .. }, Doing::Tells { .. })
        | (Doing::Asks { .. }, Doing::Asks { .. }) => true,
        _ => known == new,
    }
}

fn put(spells: &mut Vec<Spell>, since: i64, state: State, doing: Doing) {
    let last = spells.last();
    let step = last.and_then(|last| last.step.clone());
    let steps = last.and_then(|last| last.steps);
    while spells.pop_if(|last| last.from >= since).is_some() {}
    if let Some(last) = spells.last_mut() {
        last.to = Some(since);
    }
    spells.push(Spell {
        from: since,
        to: None,
        state,
        doing,
        step,
        steps,
    });
}

fn doing(deed: &Deed) -> Doing {
    match deed {
        Deed::Reads => Doing::Reads,
        Deed::LooksUp => Doing::LooksUp,
        Deed::Edits { files } => match files.first() {
            Some(file) => Doing::Edits {
                path: file.path.clone(),
            },
            None => Doing::Thinks,
        },
        Deed::Runs { category, .. } => Doing::Runs {
            note: String::new(),
            category: *category,
        },
        Deed::Calls { server, tool } => Doing::Calls {
            server: server.clone(),
            tool: tool.clone(),
        },
        Deed::Loads { skill } => Doing::Loads {
            skill: skill.clone(),
        },
        Deed::HandsOut => Doing::HandsOut {
            title: String::new(),
        },
        Deed::Tells => Doing::Tells { whom: None },
        Deed::Plans => Doing::Plans,
        Deed::Questions => Doing::Asks {
            text: String::new(),
        },
        Deed::ShowsPlan => Doing::ShowsPlan,
        Deed::Uses { tool } => Doing::Uses { tool: tool.clone() },
    }
}

fn asks(deed: &Deed) -> Doing {
    match deed {
        Deed::Questions | Deed::ShowsPlan => doing(deed),
        _ => Doing::AskedYou {
            about: Box::new(doing(deed)),
        },
    }
}

fn cause(why: Reason) -> Why {
    match why {
        Reason::Limit => Why::Limit,
        Reason::Login => Why::Login,
        Reason::Service => Why::Service,
        Reason::Unknown => Why::Unknown,
    }
}
