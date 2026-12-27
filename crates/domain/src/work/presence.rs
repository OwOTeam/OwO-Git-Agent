//! Whether somebody still works on something. Never guessed: what an agent does
//! not write down is shown as the time of its last activity.

use serde::Serialize;

use crate::board::Agent;
use crate::time::seconds;

/// Whatever moved this recently, in seconds, can still go on.
pub const STILL_GOING: i64 = 3600;

/// Seconds. Whatever has rested for longer waits for nobody any more. Otherwise
/// a list would be full of old things that look urgent.
pub(super) const DAY: i64 = 24 * 3600;

/// What the small file says that Claude Code keeps for every open conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    Busy,
    Idle,
    /// It cannot go on before the user allows something.
    Asks,
    /// It is open, but the words about it are new to this program.
    Unsaid,
}

/// `waits_for` is what comes with "waiting". The words are those that Claude
/// Code documents for `claude agents --json` (looked up on 2026-12-26).
pub fn open(status: Option<&str>, waits_for: Option<&str>) -> Open {
    match (status, waits_for) {
        (Some("busy"), _) => Open::Busy,
        (Some("idle"), _) => Open::Idle,
        // The question stands in the record, which says more about it.
        (Some("waiting"), Some("input needed")) => Open::Busy,
        // Somebody looks at a window of the agent. Nothing is at work.
        (Some("waiting"), Some("dialog open")) => Open::Idle,
        (Some("waiting"), _) => Open::Asks,
        _ => Open::Unsaid,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Busy,
    /// In the middle of its work, and the user has to allow the next step.
    Asks,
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
        (_, Some(Open::Asks)) => Presence::Asks,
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

    /// Whether a question can still be answered although nobody can say if the
    /// conversation is open. The user may only have gone away for a while.
    pub(super) fn keeps_question(self, agent: Agent, active_at: &str, now: i64) -> bool {
        self.is_open(agent).is_none() && seconds(active_at).is_some_and(|at| now - at <= DAY)
    }

    /// Whether something without an end can still run. `apart` means that the
    /// agent does not wait for it.
    pub(super) fn lets_run(self, apart: bool) -> bool {
        match self {
            Presence::Busy | Presence::Asks | Presence::Recent => true,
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
        assert_eq!(claude(Some(Open::Asks), 9000), Presence::Asks);
        for (status, waits_for, found) in [
            ("busy", None, Open::Busy),
            ("idle", None, Open::Idle),
            ("waiting", Some("permission prompt"), Open::Asks),
            ("waiting", Some("sandbox request"), Open::Asks),
            ("waiting", None, Open::Asks),
            ("waiting", Some("input needed"), Open::Busy),
            ("waiting", Some("dialog open"), Open::Idle),
            ("dreaming", None, Open::Unsaid),
        ] {
            assert_eq!(open(Some(status), waits_for), found, "{status}");
        }
        assert_eq!(open(None, None), Open::Unsaid);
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
    fn a_question_stands_for_a_day_if_nobody_knows_whether_it_is_open() {
        let at = seconds(AT).unwrap();
        let keeps = |agent, later| Presence::Quiet.keeps_question(agent, AT, at + later);
        assert!(keeps(Agent::Codex, 2 * 3600));
        assert!(!keeps(Agent::Codex, DAY + 1));
        // Claude Code writes down that it was closed.
        assert!(!keeps(Agent::Claude, 60));
    }

    #[test]
    fn a_conversation_left_open_yesterday_is_not_worked_on() {
        let at = seconds(AT).unwrap();
        assert!(Presence::Idle.is_going(AT, at + 60));
        assert!(!Presence::Idle.is_going(AT, at + 86_400));
        assert!(!Presence::Quiet.is_going(AT, at + 60));
    }
}
