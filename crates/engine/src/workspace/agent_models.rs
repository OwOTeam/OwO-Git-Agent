//! The models Claude Code and Codex offer, and which one a task gets.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use owo_git_domain::agent_model::{AgentModel, AgentModels, Level, decide};
use owo_git_domain::board::Agent;
use owo_git_domain::model::RepoEntry;
use serde::Serialize;

use super::tasks::Task;
use super::{Workspace, lock};
use crate::agents::{self, Offer, Offers, offers};
use crate::error::{EngineError, Result};
use crate::ledger::now;

/// Asking starts a program, and the list rarely changes.
const FRESH: i64 = 10 * 60;

/// By agent and folder, because a project can have settings of its own: when it
/// was asked, and what it said.
type Known = BTreeMap<(&'static str, String), (i64, Offers)>;

#[derive(Default)]
pub(super) struct AgentOffers {
    /// Not what went wrong: it can work the next moment, after signing in.
    known: Mutex<Known>,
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
    /// The level in its settings, which counts for every model without one.
    pub effort: Option<String>,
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
        let folder = if project.is_empty() {
            self.home.data.clone()
        } else {
            let repo = self.project(project)?;
            // The agent reads settings of the project to answer this.
            self.may_see(&repo, agent)?;
            repo.path.into()
        };
        let answer = self.offers_in(agent, &folder, refresh).await;
        let error = answer.as_ref().err().map(|error| error.code);
        let offers = answer.unwrap_or_default();
        Ok(AgentOffersView {
            agent,
            installed: error != Some("agent_not_found"),
            models: offers.models,
            own: offers.own,
            effort: offers.effort,
            error: error.filter(|code| *code != "agent_not_found"),
        })
    }

    /// The next one who wants to know asks again.
    pub(super) fn forget_offers(&self) {
        lock(&self.offers.known).clear();
    }

    async fn offers_in(&self, agent: Agent, folder: &Path, refresh: bool) -> Result<Offers> {
        let calm = &self.home.data;
        std::fs::create_dir_all(calm)?;
        let name = match agent {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
        };
        let key = (name, folder.display().to_string());
        let _one = self.offers.asking.lock().await;
        let known = lock(&self.offers.known).get(&key).cloned();
        if let Some((_, offers)) = known.filter(|(at, _)| !refresh && now() - at < FRESH) {
            return Ok(offers);
        }
        let offers = offers(agent, self.program_of(agent), calm, folder).await?;
        lock(&self.offers.known).insert(key, (now(), offers.clone()));
        Ok(offers)
    }

    /// The model of a new task: chosen for it, for its project, or for all.
    /// `seen` is the one that was on screen without a choice for this task.
    pub(super) fn model_for_task(
        &self,
        repo: &RepoEntry,
        agent: Agent,
        chosen: Option<AgentModel>,
        seen: Option<AgentModel>,
    ) -> Result<AgentModel> {
        let chosen = chosen.map(checked).transpose()?;
        let settings = self.settings().agent_models;
        let (model, level) = decide(agent, chosen, &repo.agent_models, &settings);
        // Another window has decided something else, which can cost far more.
        if level != Level::Task && seen.is_some_and(|seen| seen != model) {
            let words = [model.model, model.effort].into_iter().flatten();
            let now: Vec<String> = words.collect();
            return Err(EngineError::new("agent_model_changed", now.join(" · ")));
        }
        tracing::info!(?agent, ?level, "model of a task");
        // The files of the settings can be edited by hand.
        checked(model)
    }

    /// Another model for what the user says next. The conversation goes on, so
    /// what the agent takes by itself is written down by its name.
    pub async fn change_task_model(&self, id: &str, task: &str, model: AgentModel) -> Result<Task> {
        let mut model = checked(model)?;
        let repo = self.project(id)?;
        let live = self.live_task(id, task)?;
        let now = live.task();
        rests(&now)?;
        if now.route.is_some() {
            return Err(EngineError::code("relay_route_required"));
        }
        if now.conversation.is_some() && agents::needs_names(now.agent, &model) {
            self.may_see(&repo, now.agent)?;
            let folder = Path::new(&repo.path);
            let offers = self.offers_in(now.agent, folder, false).await?;
            let named = agents::by_name(now.agent, model, &offers);
            // Without the name, the last one would go on in silence.
            model = named.ok_or_else(|| EngineError::code("agent_default_unknown"))?;
            rests(&live.task())?;
        }
        live.change(|task| {
            task.model = model.model;
            task.effort = model.effort;
        })?;
        Ok(live.task())
    }
}

fn rests(task: &Task) -> Result<()> {
    if task.state.is_closed() {
        return Err(EngineError::code("task_closed"));
    }
    if task.state.is_active() {
        return Err(EngineError::code("task_running"));
    }
    Ok(())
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
