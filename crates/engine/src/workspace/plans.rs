//! What is left of the subscriptions the agents are signed in with.

use std::collections::BTreeMap;
use std::sync::Mutex;

use owo_git_domain::board::Agent;
use owo_git_domain::pace::Outlook;
use owo_git_domain::plan::{Plan, Window, is_personal};
use owo_git_domain::quota::Level;
use owo_git_domain::time::rfc3339;
use serde::{Deserialize, Serialize};

use super::paces::Paces;
use super::{Workspace, lock};
use crate::agents::{Account, account};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::{Home, read_json, write_json};

/// Asking starts a program, which takes a second or two.
const FRESH: i64 = 10 * 60;
const AGENTS: [(Agent, &str, &str); 2] = [
    (Agent::Codex, "codex", "Codex"),
    (Agent::Claude, "claude", "Claude Code"),
];

pub(super) struct Plans {
    file: std::path::PathBuf,
    all: Mutex<BTreeMap<String, Plan>>,
    paces: Paces,
    /// The last answer, or why there was none. Not kept over a restart.
    accounts: Mutex<BTreeMap<String, Result<Account>>>,
    /// The programs are asked once, however many windows want to know.
    asking: tokio::sync::Mutex<()>,
}

impl Plans {
    pub fn open(home: &Home) -> Result<Self> {
        let file = home.data.join("plans.json");
        Ok(Plans {
            all: Mutex::new(read_json(&file)?.unwrap_or_default()),
            paces: Paces::open(home),
            accounts: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
            file,
        })
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut Plan)) -> Result<()> {
        let mut all = lock(&self.all);
        let mut next = all.clone();
        change(next.entry(id.to_owned()).or_default());
        write_json(&self.file, &next)?;
        *all = next;
        Ok(())
    }

    /// What a program has just told.
    fn learn(&self, id: &str, windows: &[Window]) -> Result<()> {
        let now = now();
        self.paces.read(id, windows, now);
        self.change(id, |plan| {
            plan.windows = windows.to_vec();
            plan.checked_at = now;
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanView {
    pub agent: Agent,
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
    pub windows: Vec<WindowView>,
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanChange {
    pub watched: bool,
    /// `None` goes back to a fifth.
    pub threshold: Option<u8>,
}

impl Workspace {
    pub async fn plans(&self, refresh: bool) -> Result<Vec<PlanView>> {
        let _one = self.plans.asking.lock().await;
        let old = |id: &str| {
            let checked = lock(&self.plans.all)
                .get(id)
                .map_or(0, |plan| plan.checked_at);
            // Whoever never used an agent here does not want it to be started.
            let known = lock(&self.plans.accounts).contains_key(id);
            checked > 0 && (!known || now() - checked > FRESH)
        };
        let ask = async |(agent, id, _): (Agent, &str, &str)| {
            if refresh || old(id) {
                self.ask_plan(agent, id).await
            } else {
                Ok(())
            }
        };
        tokio::try_join!(ask(AGENTS[0]), ask(AGENTS[1]))?;
        let chatgpt = self.chatgpt_payer().await;
        let view = |agent| self.plan_view(agent, chatgpt.as_deref());
        Ok(AGENTS.map(view).to_vec())
    }

    pub(super) async fn ask_plan_of(&self, agent: Agent) {
        let _one = self.plans.asking.lock().await;
        for (_, id, _) in AGENTS.iter().filter(|(other, _, _)| *other == agent) {
            if let Err(error) = self.ask_plan(agent, id).await {
                tracing::warn!(%error, "limits not read");
            }
        }
    }

    async fn ask_plan(&self, agent: Agent, id: &str) -> Result<()> {
        // A project could bring settings of its own.
        let folder = &self.home.data;
        std::fs::create_dir_all(folder)?;
        let answer = account(agent, self.program_of(agent), folder).await;
        if let Ok(account) = &answer {
            self.plans.learn(id, &account.windows)?;
        }
        lock(&self.plans.accounts).insert(id.to_owned(), answer);
        Ok(())
    }

    /// Codex also tells while it works.
    pub(super) fn see_plan(&self, agent: Agent, windows: &[Window]) {
        for (_, id, _) in AGENTS.iter().filter(|(other, _, _)| *other == agent) {
            if let Err(error) = self.plans.learn(id, windows) {
                tracing::warn!(%error, "limits not written down");
            }
        }
    }

    /// `chatgpt` is the address of the account whose plan answers questions.
    fn plan_view(
        &self,
        (agent, id, name): (Agent, &str, &'static str),
        chatgpt: Option<&str>,
    ) -> PlanView {
        let plan = lock(&self.plans.all).get(id).cloned().unwrap_or_default();
        let answer = lock(&self.plans.accounts).get(id).cloned();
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
            agent,
            name,
            installed: error != Some("agent_not_found"),
            signed_in: account.signed_in,
            subscription: account.subscription,
            with_chatgpt: is_same(&account, chatgpt),
            kind: account.kind,
            gateway: account.gateway,
            watched: !plan.off,
            threshold: plan.threshold(),
            own_threshold: plan.threshold.is_some(),
            windows: windows.collect(),
            checked_at: (plan.checked_at > 0).then(|| rfc3339(plan.checked_at)),
            error: error.filter(|code| *code != "agent_not_found"),
        }
    }

    pub async fn change_plan(&self, agent: Agent, change: &PlanChange) -> Result<PlanView> {
        if change.threshold.is_some_and(|percent| percent > 99) {
            return Err(EngineError::new("bad_request", "threshold"));
        }
        let known = AGENTS.into_iter().find(|(other, _, _)| *other == agent);
        let known = known.ok_or_else(|| EngineError::new("bad_request", "agent"))?;
        self.plans.change(known.1, |plan| {
            plan.off = !change.watched;
            plan.threshold = change.threshold;
        })?;
        let chatgpt = self.chatgpt_payer().await;
        Ok(self.plan_view(known, chatgpt.as_deref()))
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
