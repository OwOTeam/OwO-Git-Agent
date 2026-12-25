//! The models Claude Code and Codex offer, and which one a task gets.

use std::collections::BTreeMap;
use std::sync::Mutex;

use owo_git_domain::agent_model::{AgentModel, AgentModels, decide};
use owo_git_domain::board::Agent;
use owo_git_domain::model::RepoEntry;
use serde::Serialize;

use super::tasks::Task;
use super::{Workspace, lock};
use crate::agents::{Offer, Offers, offers};
use crate::error::{EngineError, Result};
use crate::ledger::now;

/// Asking starts a program, and the list rarely changes.
const FRESH: i64 = 10 * 60;

/// When it was asked, and what it said.
type Answer = (i64, Result<Offers>);

#[derive(Default)]
pub(super) struct AgentOffers {
    /// By agent and folder, because a project can have settings of its own.
    known: Mutex<BTreeMap<(&'static str, String), Answer>>,
    /// The programs are asked once, however many windows want to know.
    asking: tokio::sync::Mutex<()>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentOffersView {
    pub agent: Agent,
    pub installed: bool,
    pub models: Vec<Offer>,
    /// What the agent takes without a choice. Empty where nobody knows.
    pub own: AgentModel,
    /// Why there is no list. A name can be typed all the same.
    pub error: Option<&'static str>,
}

impl Workspace {
    /// `project` is empty for the settings of the whole program.
    pub async fn agent_offers(
        &self,
        agent: Agent,
        project: &str,
        refresh: bool,
    ) -> Result<AgentOffersView> {
        let calm = &self.home.data;
        std::fs::create_dir_all(calm)?;
        let folder = if project.is_empty() {
            calm.clone()
        } else {
            self.project(project)?.path.into()
        };
        let name = match agent {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
        };
        let key = (name, folder.display().to_string());
        let _one = self.offers.asking.lock().await;
        let known = lock(&self.offers.known).get(&key).cloned();
        let known = known.filter(|(at, _)| !refresh && now() - at < FRESH);
        let answer = if let Some((_, answer)) = known {
            answer
        } else {
            let answer = offers(agent, self.program_of(agent), calm, &folder).await;
            lock(&self.offers.known).insert(key, (now(), answer.clone()));
            answer
        };
        let error = answer.as_ref().err().map(|error| error.code);
        let Offers { models, own } = answer.unwrap_or_default();
        Ok(AgentOffersView {
            agent,
            installed: error != Some("agent_not_found"),
            models,
            own,
            error: error.filter(|code| *code != "agent_not_found"),
        })
    }

    /// The model of a new task: chosen for it, for its project, or for all.
    pub(super) fn model_for_task(
        &self,
        repo: &RepoEntry,
        agent: Agent,
        chosen: Option<AgentModel>,
    ) -> Result<AgentModel> {
        let chosen = chosen.map(checked).transpose()?;
        let settings = self.settings().agent_models;
        let (model, level) = decide(agent, chosen, &repo.agent_models, &settings);
        tracing::info!(?agent, ?level, "model of a task");
        // The files of the settings can be edited by hand.
        checked(model)
    }

    /// Another model for what the user says next. The conversation goes on.
    pub fn change_task_model(&self, id: &str, task: &str, model: AgentModel) -> Result<Task> {
        let model = checked(model)?;
        let live = self.live_task(id, task)?;
        let state = live.task().state;
        if state.is_closed() {
            return Err(EngineError::code("task_closed"));
        }
        if state.is_active() {
            return Err(EngineError::code("task_running"));
        }
        live.change(|task| {
            task.model = model.model;
            task.effort = model.effort;
        })?;
        Ok(live.task())
    }
}

/// Before they are saved: later, these names become arguments of a program.
pub(super) fn check_models(models: &AgentModels) -> Result<()> {
    if models.is_valid() {
        return Ok(());
    }
    Err(EngineError::code("agent_model_invalid"))
}

fn checked(model: AgentModel) -> Result<AgentModel> {
    let model = model.tidy();
    if model.is_valid() {
        return Ok(model);
    }
    Err(EngineError::code("agent_model_invalid"))
}
