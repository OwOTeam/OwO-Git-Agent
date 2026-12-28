//! What is left of the subscriptions the agents are signed in with.

mod copy;
mod refresh;
mod saved;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use owo_git_domain::board::Agent;
use owo_git_domain::pace::Outlook;
use owo_git_domain::plan::{
    Credits, MAX_KEEP, Plan, USUAL_KEEP_SESSION, USUAL_KEEP_WEEK, Window, is_personal,
};
use owo_git_domain::quota::Level;
use owo_git_domain::time::rfc3339;
use serde::{Deserialize, Serialize};

use super::paces::Paces;
use super::programs::Program;
use super::{Workspace, lock};
use crate::agents::{Account, account, antigravity_account};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::Home;
use saved::Saved;

/// Asking starts a program, which takes a second or two.
pub(super) const FRESH: i64 = 10 * 60;
pub(super) const PROGRAMS: [Program; 3] = [Program::Codex, Program::Claude, Program::Antigravity];

pub(super) struct Plans {
    saved: Arc<Saved>,
    pub(super) paces: Paces,
    /// Alarms whose time had come, each by its subscription and its reset.
    overdue: Mutex<BTreeSet<(String, i64)>>,
    /// When each agent was last asked, including failed or timed-out tries.
    tried: Mutex<BTreeMap<String, i64>>,
    /// The last answer, or why there was none. Not kept over a restart.
    accounts: Mutex<BTreeMap<String, Result<Account>>>,
    /// The programs are asked once, however many windows want to know.
    asking: tokio::sync::Mutex<()>,
}

impl Plans {
    pub fn open(home: &Home) -> Result<Self> {
        Ok(Plans {
            saved: Arc::new(Saved::open(home.data.join("plans.json"))?),
            paces: Paces::open(home),
            overdue: Mutex::default(),
            tried: Mutex::default(),
            accounts: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
        })
    }

    /// What a program has just told: all limits, or only some of them.
    /// `credits` is `None` if it did not say anything about them.
    fn learn(
        &self,
        id: &str,
        windows: &[Window],
        credits: Option<&Option<Credits>>,
        is_all: bool,
    ) -> Result<()> {
        let now = now();
        self.paces.read(id, windows, is_all, now);
        self.saved.change(id, |plan| {
            if is_all {
                plan.windows = windows.to_vec();
            } else {
                plan.update(windows);
            }
            if let Some(credits) = credits {
                plan.credits.clone_from(credits);
            }
            plan.checked_at = now;
        })
    }

    /// Something should be used up by now. Whether it is shows one more
    /// reading, and only one for each period, even if nobody answers.
    fn is_overdue(&self, id: &str) -> bool {
        let now = now();
        let mut looked_up = lock(&self.overdue);
        looked_up.retain(|(_, reset)| *reset > now);
        let mut is_new = false;
        for reset in self.paces.overdue(id, now) {
            is_new |= looked_up.insert((id.to_owned(), reset));
        }
        is_new
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanView {
    pub agent: Program,
    pub name: &'static str,
    pub installed: bool,
    pub signed_in: bool,
    /// Signed in with a subscription, and not with a key for an API.
    pub subscription: bool,
    /// Which one, in the words of the provider, such as "plus".
    pub kind: Option<String>,
    /// The ChatGPT account that answers questions is the same one. OpenAI does
    /// not tell other programs what is left, so this is how to know it.
    pub with_chatgpt: bool,
    /// The user sends the requests to another address.
    pub gateway: bool,
    pub watched: bool,
    /// Percent that is left when the warning comes.
    pub threshold: u8,
    pub own_threshold: bool,
    /// Percent kept back for the user, for five hours and for a week.
    pub keep_session: u8,
    pub keep_week: u8,
    #[serde(flatten)]
    pub guard: super::reserve::GuardView,
    pub windows: Vec<WindowView>,
    /// What pays once the subscription is used up. `None` if there is nothing,
    /// or if nobody says so.
    pub credits: Option<Credits>,
    pub checked_at: Option<String>,
    pub error: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WindowView {
    pub minutes: Option<i64>,
    pub scope: Option<String>,
    /// Percent.
    pub left: u8,
    pub level: Level,
    pub resets_at: Option<String>,
    /// Whether it lasts until then.
    pub pace: Outlook,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlanChange {
    pub watched: Option<bool>,
    /// `None` goes back to a fifth when `watched` is sent; left alone otherwise.
    pub threshold: Option<u8>,
    /// Percent kept back for the user, 0 to 90.
    pub keep_session: Option<u8>,
    pub keep_week: Option<u8>,
    pub stop_at_reserve: Option<bool>,
    pub allow_until_reset: Option<bool>,
    pub seen_reset: Option<String>,
}

impl Workspace {
    pub async fn plans(&self, refresh: bool) -> Result<Vec<PlanView>> {
        let _one = self.plans.asking.lock().await;
        if refresh {
            // After signing in to another account, the models are others, too.
            self.forget_offers();
        }
        let ask = async |program: Program| {
            if refresh || self.due(program, false) {
                self.ask_plan(program, refresh).await
            } else {
                Ok(())
            }
        };
        tokio::try_join!(ask(PROGRAMS[0]), ask(PROGRAMS[1]), ask(PROGRAMS[2]))?;
        Ok(self.saved_plans().await)
    }

    /// The hidden window uses the readings already here, without starting an agent.
    pub async fn saved_plans(&self) -> Vec<PlanView> {
        let chatgpt = self.chatgpt_payer().await;
        let view = |program| self.plan_view(program, chatgpt.as_deref());
        PROGRAMS.map(view).to_vec()
    }

    /// As it was asked for last. Nobody is asked for this.
    pub(super) fn known_plan(&self, agent: Agent) -> Option<Plan> {
        self.plans.saved.row(Program::from(agent).id())
    }

    pub(super) async fn ask_plan_of(&self, agent: Agent) {
        let _one = self.plans.asking.lock().await;
        if let Err(error) = self.ask_plan(Program::from(agent), false).await {
            tracing::warn!(%error, "limits not read");
        }
    }

    async fn program_account(&self, program: Program, folder: &Path) -> Result<Account> {
        let path = self.path_of(program);
        match program.as_agent() {
            Some(agent) => account(agent, path, folder).await,
            None => antigravity_account(path, folder).await,
        }
    }

    async fn ask_plan(&self, program: Program, refresh: bool) -> Result<()> {
        let id = program.id();
        lock(&self.plans.tried).insert(id.to_owned(), now());
        // A project could bring settings of its own.
        let folder = &self.home.data;
        std::fs::create_dir_all(folder)?;
        let had_limits = self
            .plans
            .saved
            .row(id)
            .is_some_and(|plan| !plan.windows.is_empty());
        let answer = match self.program_account(program, folder).await {
            // A subscription does not lose its limits. The answer was incomplete.
            Ok(account) if account.subscription && account.windows.is_empty() && had_limits => {
                Err(EngineError::new("agent_failed", "no limits"))
            }
            answer => answer,
        };
        if let Ok(account) = &answer {
            let credits = Some(&account.credits);
            self.plans.learn(id, &account.windows, credits, true)?;
        }
        if program == Program::Antigravity {
            self.plans.saved.after_antigravity_usage(
                self.path_of(program),
                folder,
                &answer,
                refresh,
            );
        }
        lock(&self.plans.accounts).insert(id.to_owned(), answer);
        self.reserve_changed(program);
        Ok(())
    }

    /// Codex also tells while it works, but only the limit it has just used.
    pub(super) fn see_plan(
        &self,
        agent: Agent,
        windows: &[Window],
        credits: Option<&Option<Credits>>,
    ) {
        let id = Program::from(agent).id();
        if let Err(error) = self.plans.learn(id, windows, credits, false) {
            tracing::warn!(%error, "limits not written down");
        } else {
            self.reserve_changed(agent.into());
        }
    }

    /// What the last look at the subscription of an agent said: whether credits
    /// pay now, if somebody knows it, and whether there are any.
    pub(super) fn beside_plan(&self, agent: Agent) -> (Option<bool>, bool) {
        let plan = self.plans.saved.row(Program::from(agent).id());
        plan.map_or((Some(false), false), |plan| {
            (plan.is_beyond(now()), plan.credits.is_some())
        })
    }

    /// Stored plan and last in-memory answer, without starting the agent.
    pub(super) fn plan_row(&self, id: &str) -> (Plan, Option<Result<Account>>) {
        let plan = self.plans.saved.row(id).unwrap_or_default();
        let answer = lock(&self.plans.accounts).get(id).cloned();
        (plan, answer)
    }

    /// Whether the binary is available, without starting it when never asked.
    pub(super) fn plan_installed(
        &self,
        program: Program,
        answer: &Option<Result<Account>>,
    ) -> bool {
        let path = self.path_of(program);
        let on_disk = path.is_file() && (path.is_absolute() || path.components().count() > 1);
        match answer {
            Some(Ok(_)) => true,
            Some(Err(error)) => error.code != "agent_not_found",
            None => on_disk,
        }
    }

    /// `chatgpt` is the address of the account whose plan answers questions.
    fn plan_view(&self, program: Program, chatgpt: Option<&str>) -> PlanView {
        let id = program.id();
        let (plan, answer) = self.plan_row(id);
        let installed = self.plan_installed(program, &answer);
        let error = answer.as_ref().and_then(|answer| answer.as_ref().err());
        let error = error.map(|error| error.code);
        let account = answer.and_then(Result::ok).unwrap_or_default();
        let now = now();
        let windows = plan.windows.iter().map(|window| WindowView {
            minutes: window.minutes,
            scope: window.scope.clone(),
            left: window.left(now),
            level: plan.level(window, now),
            resets_at: window.resets_at.filter(|at| *at > now).map(rfc3339),
            pace: self.plans.paces.outlook(id, window, now),
        });
        PlanView {
            agent: program,
            name: program.name(),
            installed,
            signed_in: account.signed_in,
            subscription: account.subscription,
            with_chatgpt: is_same(&account, chatgpt),
            kind: if program == Program::Antigravity && installed {
                self.plans.saved.tier_name()
            } else {
                account.kind
            },
            gateway: account.gateway,
            watched: !plan.off,
            threshold: plan.threshold(),
            own_threshold: plan.threshold.is_some(),
            keep_session: plan.keep_session(),
            keep_week: plan.keep_week(),
            guard: self.guard_view(program),
            windows: windows.collect(),
            credits: plan.credits,
            checked_at: (plan.checked_at > 0).then(|| rfc3339(plan.checked_at)),
            error: error.filter(|code| *code != "agent_not_found"),
        }
    }

    pub async fn change_plan(&self, program: Program, change: &PlanChange) -> Result<PlanView> {
        if change.threshold.is_some_and(|percent| percent > 99) {
            return Err(EngineError::new("bad_request", "threshold"));
        }
        if change
            .keep_session
            .is_some_and(|percent| percent > MAX_KEEP)
        {
            return Err(EngineError::new("bad_request", "keep_session"));
        }
        if change.keep_week.is_some_and(|percent| percent > MAX_KEEP) {
            return Err(EngineError::new("bad_request", "keep_week"));
        }
        let ordinary = change.watched.is_some()
            || change.threshold.is_some()
            || change.keep_session.is_some()
            || change.keep_week.is_some();
        if ordinary && (change.allow_until_reset.is_some() || change.seen_reset.is_some()) {
            return Err(EngineError::new("bad_request", "seen_reset"));
        }
        if ordinary {
            self.plans.saved.change(program.id(), |plan| {
                if let Some(watched) = change.watched {
                    plan.off = !watched;
                    plan.threshold = change.threshold;
                } else if let Some(threshold) = change.threshold {
                    plan.threshold = Some(threshold);
                }
                if let Some(percent) = change.keep_session {
                    plan.keep_session = (percent != USUAL_KEEP_SESSION).then_some(percent);
                }
                if let Some(percent) = change.keep_week {
                    plan.keep_week = (percent != USUAL_KEEP_WEEK).then_some(percent);
                }
            })?;
        }
        self.change_reserve(program, change)?;
        let chatgpt = self.chatgpt_payer().await;
        Ok(self.plan_view(program, chatgpt.as_deref()))
    }
}

/// Whether both use the same limits. Who works for an organisation can have a
/// plan of their own with the same address.
fn is_same(account: &Account, chatgpt: Option<&str>) -> bool {
    let kind = account.kind.as_deref().unwrap_or_default();
    let email = account.email.as_deref().zip(chatgpt);
    is_personal(kind) && email.is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_the_same_account_for_the_same() {
        let account = |kind: &str| Account {
            kind: Some(kind.to_owned()),
            email: Some("Me@example.com".to_owned()),
            ..Account::default()
        };
        assert!(is_same(&account("pro"), Some("me@example.com")));
        assert!(!is_same(&account("pro"), Some("you@example.com")));
        assert!(!is_same(&account("pro"), None));
        assert!(!is_same(&account("business"), Some("me@example.com")));
        assert!(!is_same(&Account::default(), Some("me@example.com")));
    }
}
