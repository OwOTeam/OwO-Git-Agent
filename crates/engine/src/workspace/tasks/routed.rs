use super::{Live, Task, TaskRoute, Workspace, route};
use crate::{EngineError, Result};
use owo_git_domain::usage::Record;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskResult {
    NothingDone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskBill {
    pub requests: u64,
    pub incomplete: bool,
    pub cost: Option<u64>,
}

impl Default for TaskBill {
    fn default() -> Self {
        Self {
            requests: 0,
            incomplete: false,
            cost: Some(0),
        }
    }
}

impl Live {
    /// Called once, from the same ledger entry that records the upstream bill.
    pub(crate) fn count_request(&self, record: &Record) -> Result<()> {
        self.change(|task| {
            let Some(bill) = &mut task.bill else { return };
            bill.requests += 1;
            bill.incomplete |= record.tokens.is_none();
            bill.cost = bill
                .cost
                .zip(record.cost)
                .and_then(|(a, b)| a.checked_add(b));
            if let Some(tokens) = record.tokens {
                task.tokens += tokens;
            }
        })
    }
}

impl Workspace {
    /// A new destination starts with an empty agent history. Project changes
    /// and the task's own log stay available to the user.
    pub async fn change_task_route(
        &self,
        project: &str,
        task: &str,
        route: TaskRoute,
        seen: Option<&str>,
    ) -> Result<Task> {
        let repo = self.project(project)?;
        let live = self.live_task(project, task)?;
        let _starting = live.starting.lock().await;
        let old = live.task();
        if old.route.is_none() {
            return Err(EngineError::code("relay_route_required"));
        }
        if old.state.is_active() {
            return Err(EngineError::code("task_running"));
        }
        if old.state.is_closed() {
            return Err(EngineError::code("task_closed"));
        }
        let binding = self.bind_task(&repo, &route, old.permission, seen).await?;
        let name = self.name_of(&route.provider);
        live.change(|task| {
            task.agent = route::executor(&route.provider);
            task.model = Some(route.model.clone());
            task.route = Some(route.clone());
            task.provider_name = Some(name);
            task.payer = Some(binding.payer);
            task.binding = Some(binding);
            task.conversation = None;
            task.works = None;
            task.counted = None;
        })?;
        self.remember_route(&repo.id, Some(&route));
        Ok(live.task())
    }
}

// finish() never overwrites a user's refusal with a later success event.
pub(super) fn worked(live: &Live, start: usize) -> bool {
    use owo_git_domain::task::{Outcome, Step};
    super::lock(&live.task)
        .steps
        .iter()
        .skip(start)
        .any(|step| {
            let Step::Tool {
                name,
                about,
                outcome: Outcome::Done,
                ..
            } = step
            else {
                return false;
            };
            !matches!(
                name.as_str(),
                "AskUserQuestion"
                    | "request_user_input"
                    | "ExitPlanMode"
                    | "EnterPlanMode"
                    | "mcp__owo__approve"
                    | "mcp__owo__ask_talk"
            ) && !(name == "owo" && matches!(about.as_str(), "approve" | "ask_talk"))
        })
}
