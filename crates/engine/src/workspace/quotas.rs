//! Read-only `quotas` tool: tells agents what is left of each installed
//! agent's subscription and the user's reserve line, without accounts, emails,
//! money or reading history.

use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::plan::{Plan, period_name};
use owo_git_domain::time::rfc3339;
use serde::Serialize;
use serde_json::{Value, json};

use super::Workspace;
use super::plans::{AGENTS, FRESH};
use super::tools::Tool;
use crate::ledger::now;

/// Asking takes a second or two, and far longer on a busy computer. After that the
/// last reading is better than none. Codex gives up on a tool after a minute.
const QUOTA_WAIT: Duration = Duration::from_secs(20);

pub(super) const QUOTAS: Tool = Tool {
    name: "quotas",
    about: "What is left of each installed agent's subscription: length, scope, left_percent, resets_at, lasts, read_at, and the user's reserve line (keep, reached) for 5h and week limits.",
    arguments: &[],
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct AgentQuota {
    name: &'static str,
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
    pub(super) async fn agent_quotas(&self) -> Value {
        let slow = tokio::time::timeout(QUOTA_WAIT, self.plans(false))
            .await
            .is_err();
        let now = now();
        let rows: Vec<AgentQuota> = AGENTS
            .into_iter()
            .filter_map(|(agent, id, name)| self.quota_of(agent, id, name, now, slow))
            .collect();
        json!(rows)
    }

    fn quota_of(
        &self,
        agent: Agent,
        id: &str,
        name: &'static str,
        now: i64,
        slow: bool,
    ) -> Option<AgentQuota> {
        let (plan, answer) = self.plan_row(id);
        let program = self.program_of(agent);
        let on_disk =
            program.is_file() && (program.is_absolute() || program.components().count() > 1);
        let installed = match &answer {
            Some(Ok(_)) => true,
            Some(Err(error)) => error.code != "agent_not_found",
            None => on_disk,
        };
        if !installed {
            return None;
        }
        let read_at = (plan.checked_at > 0).then(|| rfc3339(plan.checked_at));
        let empty = |state, why| {
            Some(AgentQuota {
                name,
                state,
                why,
                read_at: None,
                limits: None,
            })
        };
        let limits = || self.limit_entries(id, &plan, now);
        match answer {
            Some(Err(_)) => {
                if plan.windows.is_empty() {
                    empty("unreadable", Some("read_failed"))
                } else {
                    Some(AgentQuota {
                        name,
                        state: "stale",
                        why: Some("read_failed"),
                        read_at,
                        limits: Some(limits()),
                    })
                }
            }
            Some(Ok(account)) => {
                if account.gateway {
                    return empty("gateway", None);
                }
                if !account.signed_in {
                    return empty("signed_out", None);
                }
                if !account.subscription {
                    return empty("not_subscription", None);
                }
                if plan.windows.is_empty() {
                    return Some(AgentQuota {
                        name,
                        state: "no_limits",
                        why: None,
                        read_at,
                        limits: None,
                    });
                }
                let old = now - plan.checked_at > FRESH;
                let (state, why) = if !old {
                    ("ok", None)
                } else if slow {
                    ("stale", Some("slow"))
                } else {
                    ("stale", Some("old"))
                };
                Some(AgentQuota {
                    name,
                    state,
                    why,
                    read_at,
                    limits: Some(limits()),
                })
            }
            None => {
                if plan.checked_at == 0 {
                    // Nobody has looked at it in the program, so it is not started here.
                    return empty("unclear", Some("never_read"));
                }
                let why = Some(if slow { "slow" } else { "old" });
                if plan.windows.is_empty() {
                    empty("unreadable", why)
                } else {
                    Some(AgentQuota {
                        name,
                        state: "stale",
                        why,
                        read_at,
                        limits: Some(limits()),
                    })
                }
            }
        }
    }

    fn limit_entries(&self, id: &str, plan: &Plan, now: i64) -> Vec<LimitQuota> {
        plan.windows
            .iter()
            .map(|window| LimitQuota {
                length: period_name(window.minutes),
                scope: window.scope.clone(),
                left_percent: window.left(now),
                resets_at: window.resets_at.filter(|at| *at > now).map(rfc3339),
                lasts: self.plans.paces.outlook(id, window, now).lasts(),
                keep: plan.keep_for(window),
                reached: plan.reached(window, now),
            })
            .collect()
    }
}
