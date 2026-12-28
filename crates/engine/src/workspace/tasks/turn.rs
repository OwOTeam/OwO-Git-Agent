//! Lets the agent of a task work: once for what the user said, and again when
//! the check of the project failed.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::board::Agent;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::task::{Permission, State, Step};
use tokio::sync::mpsc;

use super::super::tools::FREE_TOOLS;
use super::super::{Workspace, lock};
use super::live::Live;
use crate::agents::{self, End, Event, Order, Pushing, Session, Start, Tools};
use crate::error::{EngineError, Result};
use crate::git::Git;

/// An agent at work, until it has said everything.
struct Turn {
    token: String,
    events: mpsc::Receiver<Event>,
}

// If the caller cancels an in-flight handshake, no token survives.
struct Registering<'a>(&'a Workspace, Option<String>);
impl Drop for Registering<'_> {
    fn drop(&mut self) {
        if let Some(token) = self.1.take() {
            self.0.end_turn(&token);
        }
    }
}

impl Workspace {
    pub(super) async fn before_task(&self, agent: Agent) -> Result<()> {
        self.check_plan(agent, true).await;
        self.may_start_turn(agent)
    }

    fn may_start_turn(&self, agent: Agent) -> Result<()> {
        match self.reserve_stop(agent) {
            Some(hit) => Err(hit.error()),
            None => Ok(()),
        }
    }

    pub(super) async fn run_task(
        self: &Arc<Self>,
        repo: &RepoEntry,
        live: &Arc<Live>,
        text: &str,
    ) -> Result<()> {
        let said = Step::User {
            text: text.to_owned(),
        };
        let mut turn = self.begin_turn(repo, live, text, Some(said)).await?;
        let (workspace, live, repo) = (Arc::clone(self), Arc::clone(live), repo.clone());
        self.tasks.running.spawn(async move {
            loop {
                let ended = workspace.follow_task(&repo.id, &live, turn.events).await;
                workspace.end_turn(&turn.token);
                let Some(mut end) = ended else {
                    let _ = live.change(|task| {
                        owo_git_domain::task::cut_off(&mut task.steps);
                        task.state = State::Stopped;
                    });
                    break;
                };
                // The last file is safe and the old session is disconnected.
                // Keep a fresh stop reported during this turn even if a full
                // reading would now fail.
                let agent = live.task().agent;
                if !workspace.tasks.stopping.load(Ordering::Relaxed) {
                    if workspace.reserve_stop(agent).is_none() {
                        workspace.ask_plan_of(agent).await;
                    }
                    if end == End::Done
                        && let Some(hit) = workspace.reserve_stop(agent)
                    {
                        let error = hit.error();
                        end = End::Failed {
                            code: error.code,
                            detail: error.detail,
                        };
                    }
                }
                if let Err(error) = live.follow(Event::Ended(end)) {
                    tracing::warn!(%error, "task not written down");
                    break;
                }
                // The step of the check already says why it goes on.
                let Some(text) = workspace.check_task(&repo, &live).await else {
                    break;
                };
                workspace.check_plan(live.task().agent, true).await;
                if workspace.tasks.stopping.load(Ordering::Relaxed) {
                    let _ = live.change(|task| task.state = State::Stopped);
                    break;
                }
                match workspace.begin_turn(&repo, &live, &text, None).await {
                    Ok(next) => turn = next,
                    Err(error) => {
                        let _ = live.change(|task| {
                            task.problem(error.code, error.detail);
                        });
                        break;
                    }
                }
            }
        });
        Ok(())
    }

    fn end_turn(&self, token: &str) {
        let ended = lock(&self.tasks.tokens).remove(token);
        if let Some(access) = ended {
            access.live.disconnect();
            self.end_sharing(&access.connection);
        }
    }

    /// Starts the agent and tells it something.
    async fn begin_turn(
        &self,
        repo: &RepoEntry,
        live: &Arc<Live>,
        text: &str,
        said: Option<Step>,
    ) -> Result<Turn> {
        let task = live.task();
        let address = self.tasks.address.get().cloned().unwrap_or_default();
        let token = super::super::terminals::random_id()? + &super::super::terminals::random_id()?;
        let git = Git::new(&repo.path);
        let pushing = if task.push && task.permission != Permission::Plan {
            Pushing::Alone(git.submodules_on_push().await?)
        } else {
            let (remotes, push_only) = git.raw_addresses().await?;
            Pushing::Refused { remotes, push_only }
        };
        let own = || PathBuf::from(&repo.path);
        let folder = task.tree.map_or_else(own, |tree| tree.folder);
        let (beyond, credits) = self.beside_plan(task.agent);
        let access = super::access::Access::new(self, live, &address)?;
        let start = Start {
            program: self.program_of(task.agent).to_owned(),
            folder: folder.clone(),
            permission: task.permission,
            pushing,
            model: AgentModel {
                model: task.model,
                effort: task.effort,
            },
            beyond,
            credits,
            resume: task.conversation,
            counted: task.counted,
            guard: access.folder(),
            tools: Tools {
                url: format!("{address}/api/v1/mcp"),
                token: token.clone(),
                free: FREE_TOOLS.to_vec(),
            },
        };
        self.may_start_turn(task.agent)?;
        // Before the start: the agent may use a tool at once.
        {
            let mut tokens = lock(&self.tasks.tokens);
            if self.tasks.stopping.load(Ordering::Relaxed) {
                return Err(EngineError::code("cancelled"));
            }
            live.open_round(&access.connection);
            tokens.insert(token.clone(), access);
        }
        let mut registration = Registering(self, Some(token.clone()));
        let Session { orders, events } = agents::start(task.agent, start).await?;
        tracing::info!(agent = ?task.agent, permission = ?task.permission, "task");
        live.change(|task| {
            task.steps.extend(said);
            task.state = State::Working;
        })?;
        live.connect(orders, &folder);
        if let Err(error) = live.order(Order::Say(text.to_owned())).await {
            // It would count as working, and nobody could start another one.
            live.change(|task| task.state = State::Failed)?;
            return Err(error);
        }
        registration.1 = None;
        Ok(Turn { token, events })
    }

    async fn follow_task(
        &self,
        project: &str,
        live: &Live,
        mut events: mpsc::Receiver<Event>,
    ) -> Option<End> {
        let agent = live.task().agent;
        while let Some(event) = events.recv().await {
            match &event {
                Event::Used(used) => self.ledger.task(agent, project, used),
                // What it uses is in the ledger, and must not count twice.
                Event::Known(talk) => {
                    self.talk_usage.know(vec![talk.clone()]);
                }
                Event::Limits { windows, credits } => {
                    self.see_plan(agent, windows, credits.as_ref())
                }
                _ => {}
            }
            if let Event::Asks { id, name, about } = &event
                && name == "command"
                && self.is_asked_later(live, about)
            {
                let id = id.clone();
                let _ = live.order(Order::Answer { id, allow: true }).await;
                continue;
            }
            if let Event::Ended(end) = event {
                return Some(end);
            }
            if let Err(error) = live.follow(event) {
                tracing::warn!(%error, "task not written down");
            }
        }
        // Revoke the keys before making the task available again.
        None
    }
}
