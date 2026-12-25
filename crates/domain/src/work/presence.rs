//! Whether somebody still works on something. Never guessed: what an agent does
//! not write down is shown as the time of its last activity.

use serde::Serialize;

use crate::board::Agent;
use crate::time::seconds;

/// Whatever moved this recently, in seconds, can still go on.
pub const STILL_GOING: i64 = 3600;

/// What the small file says that Claude Code keeps for every open conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    Busy,
    Idle,
    /// It is open, but the words about it are new to this program.
    Unsaid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Busy,
    /// Open, and waits for the user.
    Idle,
    /// Something happened a moment ago. More is not known.
    Recent,
    /// Closed, or nothing happened for a long time.
    Quiet,
}

fn is_recent(active_at: &str, now: i64) -> bool {
    seconds(active_at).is_some_and(|at| now - at < STILL_GOING)
}

/// `open` is `None` if the agent keeps no such file, or the conversation is
/// closed. Codex never keeps one.
pub fn presence(agent: Agent, open: Option<Open>, active_at: &str, now: i64) -> Presence {
    match (agent, open) {
        (_, Some(Open::Busy)) => Presence::Busy,
        (_, Some(Open::Idle)) => Presence::Idle,
        (Agent::Claude, None) => Presence::Quiet,
        _ if is_recent(active_at, now) => Presence::Recent,
        _ => Presence::Quiet,
    }
}

impl Presence {
    /// Whether the conversation is one of those that are worked on now. One
    /// that was left open yesterday is not.
    pub fn is_going(self, active_at: &str, now: i64) -> bool {
        self != Presence::Quiet && is_recent(active_at, now)
    }

    /// Whether the conversation can go on as it is. Codex does not write down
    /// when one is closed, so after a while nobody can say.
    pub fn is_open(self, agent: Agent) -> Option<bool> {
        match (self, agent) {
            (Presence::Quiet, Agent::Codex) => None,
            _ => Some(self != Presence::Quiet),
        }
    }

    /// Whether something without an end can still run. `apart` means that the
    /// agent does not wait for it.
    pub(super) fn lets_run(self, apart: bool) -> bool {
        match self {
            Presence::Busy | Presence::Recent => true,
            Presence::Idle => apart,
            Presence::Quiet => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "2026-12-25T10:00:00.250Z";

    #[test]
    fn says_only_what_the_agent_wrote_down() {
        let at = seconds(AT).unwrap();
        let claude = |open, later| presence(Agent::Claude, open, AT, at + later);
        assert_eq!(claude(Some(Open::Busy), 9000), Presence::Busy);
        assert_eq!(claude(Some(Open::Idle), 60), Presence::Idle);
        assert_eq!(claude(Some(Open::Unsaid), 60), Presence::Recent);
        // Closed is closed, even a second later.
        assert_eq!(claude(None, 1), Presence::Quiet);
        let codex = |later| presence(Agent::Codex, None, AT, at + later);
        assert_eq!(
            (codex(60), codex(3600)),
            (Presence::Recent, Presence::Quiet)
        );
        assert_eq!(presence(Agent::Codex, None, "?", at), Presence::Quiet);
    }

    #[test]
    fn a_conversation_left_open_yesterday_is_not_worked_on() {
        let at = seconds(AT).unwrap();
        assert!(Presence::Idle.is_going(AT, at + 60));
        assert!(!Presence::Idle.is_going(AT, at + 86_400));
        assert!(!Presence::Quiet.is_going(AT, at + 60));
    }
}
