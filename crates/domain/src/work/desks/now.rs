//! What the hooks of agents add to the records (ADR-0060): only the present.
//! They are faster, and they know that somebody was asked for a permission. The
//! records know the rest, so once they have caught up, they count again.

use super::{Doing, Mark, Spell, State};
use crate::board::Agent;
use crate::follow::{Deed, Now, Reason, Seen, Who};
use crate::work::plan::Plan;
use crate::work::presence::Presence;

use super::Why;

/// Seconds. An agent that was closed by force says nothing any more. Whoever has
/// said something this recently is still there, whatever its files say.
const ALIVE: i64 = 10;

/// A conversation can belong to a task of this program, which reads the same
/// settings and so has the same hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnTask {
    None,
    Works,
    /// It wants a permission, and gets the answer in this program.
    Waits,
}

/// What is known of somebody without a hook.
#[derive(Debug, Clone, Copy)]
pub struct Known {
    /// The last sign in the records, in milliseconds.
    pub latest: i64,
    pub presence: Presence,
    pub task: OwnTask,
    pub mark: Mark,
    pub now: i64,
}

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

/// Brings the last spell up to this moment. Returns whether the hook of this one
/// counts right now. Everything that shows a state begins here, so that no two
/// places say different things.
pub fn follow(spells: &mut Vec<Spell>, seen: &Seen, known: &Known) -> bool {
    // This program knows itself what its own tasks wait for, and nobody could
    // answer them in a terminal.
    let is_told = match known.task {
        OwnTask::None => false,
        OwnTask::Works => is_asking(seen),
        OwnTask::Waits => true,
    };
    if is_told || is_gone(seen, known) || seen.now == Now::Unclear {
        return false;
    }
    // A message can be lost, and not everything has one.
    if known.latest > seen.heard_ms {
        return true;
    }
    let end = spells.last().filter(|last| is_end(last));
    let end = end.map(|last| last.from);
    // Codex does not say that a turn broke off. The records do so at once, and
    // an end is never older than the turn that it ends.
    if end.is_some_and(|end| end >= seen.heard) {
        return true;
    }
    let (state, doing) = match &seen.now {
        Now::Thinks => (State::Working, Doing::Thinks),
        Now::Does { deed } => (State::Working, doing(deed)),
        Now::Asks { deed } => (State::YourTurn, asks(deed)),
        // How it ended is told better by the records, and only they know when
        // something in the background is over.
        _ if end.is_some() => return true,
        Now::Rests { background: 0 } => known.mark.at_rest(0),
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
    go_on(spells);
    // The records have the words of the agent for the same step.
    let is_same = |last: &Spell| !is_end(last) && is_same(&last.doing, &doing);
    if !spells.last().is_some_and(is_same) {
        put(spells, seen.since, state, doing);
    }
    if let (Now::Rests { background }, Some(last)) = (&seen.now, spells.last_mut()) {
        let left = rest(last);
        if *background == 0 {
            (last.state, last.doing) = known.mark.at_rest(left);
        }
    }
    true
}

fn is_asking(seen: &Seen) -> bool {
    matches!(seen.now, Now::Asks { .. })
}

/// Claude Code keeps a file for each open conversation, so without one it was
/// closed. Of Codex it is only known that its records have been quiet for an
/// hour, and a question can wait for longer than that.
fn is_gone(seen: &Seen, known: &Known) -> bool {
    let is_quiet = known.presence == Presence::Quiet && known.now - seen.heard > ALIVE;
    let can_wait = seen.who.agent == Agent::Codex && is_asking(seen);
    is_quiet && !can_wait
}

/// It has come to rest, and the records say how.
fn is_end(spell: &Spell) -> bool {
    match spell.doing {
        Doing::WaitsFor { .. } | Doing::Watches { .. } | Doing::Asked { .. } => true,
        // Nothing came any more. That is no end.
        Doing::Silent { .. } | Doing::CutOff => false,
        _ => !matches!(
            spell.state,
            State::Working | State::InLine | State::YourTurn
        ),
    }
}

/// The records only say that they have heard nothing for a while. The hook has,
/// so what was before still goes on.
fn go_on(spells: &mut Vec<Spell>) {
    let is_guess = |last: &mut Spell| matches!(last.doing, Doing::Silent { .. } | Doing::CutOff);
    while spells.pop_if(is_guess).is_some() {
        if let Some(last) = spells.last_mut() {
            last.to = None;
        }
    }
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

/// From `since` on it does something else. What the records know to be over
/// stays as it was, even if the hook tells of something that began before: then
/// only the message about its end is missing.
fn put(spells: &mut Vec<Spell>, since: i64, state: State, doing: Doing) {
    // A new request forgets a list that is done.
    let is_over = |last: &&Spell| is_end(last) && last.steps.is_some_and(|(done, all)| done == all);
    let last = spells.last().filter(|last| !is_over(last));
    let step = last.and_then(|last| last.step.clone());
    let steps = last.and_then(|last| last.steps);
    spells.pop_if(|last| last.to.is_none() && last.from >= since);
    let mut from = since;
    if let Some(last) = spells.last_mut() {
        from = from.max(*last.to.get_or_insert(since));
    }
    spells.push(Spell {
        from,
        to: None,
        state,
        doing,
        step,
        steps,
    });
}

/// It has said its last words, and its list ends with them.
fn rest(spell: &mut Spell) -> usize {
    let step = spell.step.take();
    let plan = spell.steps.map(|(done, all)| Plan { done, all, step });
    let Some(plan) = plan.map(Plan::at_rest) else {
        return 0;
    };
    let (done, all) = (plan.done, plan.all);
    (spell.step, spell.steps) = (plan.step, Some((done, all)));
    all.saturating_sub(done)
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
