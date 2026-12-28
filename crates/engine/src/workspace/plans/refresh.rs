//! All readers go through the same lock, retry delay and Plans::learn.
//! In the tray, no open page can be counted on to poll the subscriptions.

use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::pace::Mood;

use super::{FRESH, Program, Workspace, lock, now};

const NEAR: i64 = 120;

impl Workspace {
    /// A task or an already connected hook can need a first reading.
    pub(super) fn due(&self, program: Program, first: bool) -> bool {
        let id = program.id();
        let (plan, answer) = self.plan_row(id);
        let tried = lock(&self.plans.tried).get(id).copied().unwrap_or(0);
        if !first && plan.checked_at == 0 {
            return false;
        }
        if answer.is_none() && tried == 0 {
            return true;
        }
        let at = now();
        let near = plan.windows.iter().any(|window| {
            let Some(keep) = plan.keep_for(window) else {
                return false;
            };
            keep > 0
                && window.scope.is_none()
                && window.resets_at.is_some_and(|reset| reset > at)
                && (window.left(at) < keep + 5
                    || self.plans.paces.outlook(id, window, at).mood >= Mood::Tight)
        });
        let every = if near { NEAR } else { FRESH };
        // Partial updates during a task must not postpone a full reading forever.
        at.saturating_sub(tried) >= every || self.plans.is_overdue(id)
    }

    pub(in super::super) async fn check_plan(&self, agent: Agent, first: bool) {
        let program = Program::from(agent);
        let _one = self.plans.asking.lock().await;
        if self.due(program, first) && self.ask_plan(program, false).await.is_err() {
            lock(&self.plans.accounts).remove(program.id());
            self.refresh_reserve_gate();
        }
    }

    /// The server drops this future at shutdown. An installed Git hook may
    /// predate both the reserve check and the first visit to subscriptions.
    pub async fn watch_reserves(&self) {
        loop {
            self.refresh_reserve_gate();
            for agent in [Agent::Codex, Agent::Claude] {
                let first = self
                    .known_plan(agent)
                    .is_none_or(|plan| plan.checked_at == 0)
                    && self.hold_connected(agent);
                self.check_plan(agent, first).await;
                self.notify_reserve(agent.into());
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::Account;
    use crate::store::Home;
    use owo_git_domain::plan::{FIVE_HOURS, WEEK, Window};

    #[test]
    fn only_a_current_reading_of_this_limit_can_stop_work() {
        let home = tempfile::tempdir().unwrap();
        let ws = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let at = now();
        let window = Window {
            minutes: Some(WEEK),
            scope: None,
            used: 95,
            resets_at: Some(at + 3600),
        };
        let id = "codex";
        let plans = &ws.plans;
        let account = Account {
            signed_in: true,
            subscription: true,
            ..Account::default()
        };
        lock(&plans.accounts).insert(id.into(), Ok(account));
        let check = |time| {
            let plan = ws.known_plan(Agent::Codex).unwrap();
            ws.reached_window(id, &plan, &window, time)
        };
        plans
            .learn(id, std::slice::from_ref(&window), None, true)
            .unwrap();
        assert_eq!(check(at + 1).unwrap().keep, 5);
        assert!(check(at + FRESH + 2).is_none());
        assert!(check(at + 3600).is_none());
        let five = Window {
            minutes: Some(FIVE_HOURS),
            used: 50,
            ..window.clone()
        };
        plans.paces.read(id, &[five], false, at + FRESH + 2);
        plans
            .saved
            .change(id, |plan| plan.checked_at = at + FRESH + 2)
            .unwrap();
        assert!(check(at + FRESH + 3).is_none());
        lock(&plans.accounts).insert(id.into(), Err(crate::EngineError::code("agent_failed")));
        assert!(ws.reserve_stop(Agent::Codex).is_none());
    }

    #[test]
    fn both_limits_can_stop_work_but_the_earlier_reset_is_shown_first() {
        let home = tempfile::tempdir().unwrap();
        let ws = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let at = now();
        let window = |minutes, used, reset| Window {
            minutes: Some(minutes),
            scope: None,
            used,
            resets_at: Some(reset),
        };
        let week = window(WEEK, 95, at + 86400);
        let five = window(FIVE_HOURS, 90, at + 3600);
        let id = "codex";
        let account = Account {
            signed_in: true,
            subscription: true,
            ..Account::default()
        };
        lock(&ws.plans.accounts).insert(id.into(), Ok(account));
        ws.plans.learn(id, &[week, five], None, true).unwrap();
        let hit = || ws.reserve_stop(Agent::Codex).unwrap();
        assert_eq!(hit().minutes, FIVE_HOURS);
        assert!(hit().expires_at < hit().resets_at);
        let reset = window(FIVE_HOURS, 100, at - 1);
        ws.plans.learn(id, &[reset], None, false).unwrap();
        assert_eq!(hit().minutes, WEEK);
        let unknown = Window {
            resets_at: None,
            ..window(WEEK, 100, at)
        };
        ws.plans.learn(id, &[unknown], None, true).unwrap();
        assert!(ws.reserve_stop(Agent::Codex).is_none());
    }

    #[test]
    fn asks_just_the_agent_less_than_five_points_away_or_running_short() {
        let home = tempfile::tempdir().unwrap();
        let ws = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let at = now();
        let plans = &ws.plans;
        let window = |used| Window {
            minutes: Some(FIVE_HOURS),
            scope: None,
            used,
            resets_at: Some(at + 3 * 3600),
        };
        for (id, used) in [("claude", 85), ("codex", 86)] {
            plans.learn(id, &[window(used)], None, true).unwrap();
            lock(&plans.tried).insert(id.into(), at - NEAR);
        }
        assert!(!ws.due(Program::Claude, false));
        assert!(ws.due(Program::Codex, false));
        lock(&plans.tried).insert("codex".into(), at);
        assert!(!ws.due(Program::Codex, false));
        for (ago, used) in [(60, 10), (30, 45), (0, 80)] {
            plans
                .paces
                .read("claude", &[window(used)], true, at - ago * 60);
        }
        plans
            .saved
            .change("claude", |plan| plan.windows = vec![window(80)])
            .unwrap();
        assert!(ws.due(Program::Claude, false));
    }
}
