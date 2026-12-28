//! Read-only `quotas` tool: tells agents what is left of each installed
//! agent's subscription and the user's reserve line, without accounts, emails,
//! money or reading history.

use std::path::Path;
use std::time::Duration;

use owo_git_domain::plan::{Plan, period_name};
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use serde::Serialize;
use serde_json::{Value, json};

use super::Workspace;
use super::plans::{FRESH, PROGRAMS};
use super::programs::Program;
use super::tools::Tool;
use crate::error::{EngineError, Result};
use crate::ledger::now;

/// Asking takes a second or two, and far longer on a busy computer. After that the
/// last reading is better than none. Codex gives up on a tool after a minute.
const QUOTA_WAIT: Duration = Duration::from_secs(20);

pub(super) const QUOTAS: Tool = Tool {
    name: "quotas",
    about: "What is left of each installed agent's subscription: length, scope, left_percent, resets_at, lasts, read_at, and the user's reserve line (keep, reached) for 5h and week limits. stops_tasks and stops_terminal say where the reserve is enforced.",
    arguments: &[],
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct AgentQuota {
    name: &'static str,
    stops_tasks: bool,
    stops_terminal: bool,
    allowed_until: Option<String>,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    read_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limits: Option<Vec<LimitQuota>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct LimitQuota {
    length: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<String>,
    left_percent: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    resets_at: Option<String>,
    lasts: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reached: Option<bool>,
}

impl Workspace {
    /// The quotas belong to the user and to no project, so every folder will do,
    /// also one whose project allows no cloud model. The owner wants it like this
    /// (2026-12-27). A pause still counts.
    pub(super) async fn quotas_outside(&self, visitor: &Visitor) -> Result<String> {
        let refused = self.visits_paused().then_some("agents_paused");
        // Its folder is nobody's business here.
        let call = self.note_visit(visitor, None, Path::new(""), QUOTAS.name, refused);
        if let Some(code) = refused {
            return Err(EngineError::code(code));
        }
        let answer = self.agent_quotas().await;
        call.ended(false);
        Ok(serde_json::to_string_pretty(&answer).unwrap_or_default())
    }

    pub(super) async fn agent_quotas(&self) -> Value {
        let slow = tokio::time::timeout(QUOTA_WAIT, self.plans(false))
            .await
            .is_err();
        let now = now();
        let rows: Vec<AgentQuota> = PROGRAMS
            .into_iter()
            .filter_map(|program| self.quota_of(program, now, slow))
            .collect();
        json!(rows)
    }

    fn quota_of(&self, program: Program, now: i64, slow: bool) -> Option<AgentQuota> {
        let id = program.id();
        let name = program.name();
        let (plan, answer) = self.plan_row(id);
        if !self.plan_installed(program, &answer) {
            return None;
        }
        let read_at = (plan.checked_at > 0).then(|| rfc3339(plan.checked_at));
        let guard = self.guard_view(program);
        let active = plan.windows.iter().any(|window| {
            window.scope.is_none() && plan.keep_for(window).is_some_and(|keep| keep > 0)
        });
        let with_limits = |state, why, read_at, limits| {
            let stops_tasks = state == "ok" && active && guard.stops_tasks();
            Some(AgentQuota {
                name,
                stops_tasks,
                stops_terminal: stops_tasks && guard.hold_connected,
                allowed_until: guard.allowed_until.clone(),
                state,
                why,
                read_at,
                limits,
            })
        };
        let empty = |state, why| with_limits(state, why, None, None);
        let limits = |fresh| Some(self.limit_entries(id, &plan, now, fresh));
        let stale = |why| {
            if plan.windows.is_empty() {
                empty("unreadable", Some(why))
            } else {
                with_limits("stale", Some(why), read_at.clone(), limits(false))
            }
        };
        let old = if slow { "slow" } else { "old" };
        match answer {
            Some(Err(_)) => stale("read_failed"),
            Some(Ok(account)) if account.gateway => empty("gateway", None),
            Some(Ok(account)) if !account.signed_in => empty("signed_out", None),
            Some(Ok(account)) if !account.subscription => empty("not_subscription", None),
            Some(Ok(_)) if plan.windows.is_empty() => with_limits("no_limits", None, read_at, None),
            Some(Ok(_)) if now.saturating_sub(plan.checked_at) <= FRESH => {
                with_limits("ok", None, read_at, limits(true))
            }
            // Never start an unknown program from this tool.
            None if plan.checked_at == 0 => empty("unclear", Some("never_read")),
            _ => stale(old),
        }
    }

    fn limit_entries(&self, id: &str, plan: &Plan, now: i64, fresh: bool) -> Vec<LimitQuota> {
        plan.windows
            .iter()
            .map(|window| LimitQuota {
                length: period_name(window.minutes),
                scope: window.scope.clone(),
                left_percent: window.left(now),
                resets_at: window.resets_at.filter(|at| *at > now).map(rfc3339),
                lasts: self.plans.paces.outlook(id, window, now).lasts(),
                keep: plan.keep_for(window),
                reached: plan
                    .keep_for(window)
                    .map(|_| fresh && self.reached_window(id, plan, window, now).is_some()),
            })
            .collect()
    }
}
