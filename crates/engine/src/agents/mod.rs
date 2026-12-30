//! Claude Code and Codex, started as the user installed them (ADR-0023).
//!
//! Both programs talk in their own way. The two modules below translate it to
//! the same orders and events, so nothing else has to know which one it is.
//! For Go readers: a `Session` is a pair of channels, and a task (a goroutine)
//! between them and the process.

pub(crate) mod antigravity;
mod claude;
mod codex;
mod copy;
mod process;

use std::path::{Path, PathBuf};

use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::board::Agent;
use owo_git_domain::plan::{Credits, Window};
use owo_git_domain::task::command::{CommandDisplay, CommandOutput};
use owo_git_domain::task::{Outcome, Permission};
use owo_git_domain::usage::{Paid, Tokens};
use serde::Serialize;
use tokio::sync::mpsc;

pub use antigravity::plan as antigravity_account;
pub use claude::subject;
pub use copy::ASK_COPY;
pub(crate) use copy::{CopyTurn, TurnState, ask_copy, may_charge};
pub use process::{Pushing, Talking, command, is_installed, locate, locate_in};

use crate::error::{EngineError, Result};
use crate::workspace::CodexHome;
use tokio_util::sync::CancellationToken;

/// Everything an agent needs to begin.
#[derive(Debug, Clone)]
pub struct Start {
    pub program: PathBuf,
    pub folder: PathBuf,
    pub permission: Permission,
    pub pushing: Pushing,
    /// What is empty in it, the agent decides.
    pub model: AgentModel,
    /// The subscription was used up when somebody last looked, and there are
    /// credits beside it. `None` if nobody knows whether there are.
    pub beyond: Option<bool>,
    /// There were credits when somebody last looked, used or not.
    pub credits: bool,
    /// Goes on with this conversation of the agent.
    pub resume: Option<String>,
    /// What was already written down of it, see `Used::total`.
    pub counted: Option<Tokens>,
    pub tools: Tools,
    /// Folder with a stand-in for `git` that asks the service first.
    pub guard: Option<PathBuf>,
}

/// Where the agent finds the tools of this program (ADR-0024).
#[derive(Debug, Clone)]
pub struct Tools {
    pub url: String,
    pub token: String,
    /// Those that only read, so the agent may use them without asking.
    pub free: Vec<&'static str>,
}

/// Whether an agent can work here, and what is left of its subscription.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    pub signed_in: bool,
    /// Signed in with a subscription, and not with a key for an API.
    pub subscription: bool,
    /// The explicit login method. A quota window alone does not prove a
    /// question will be covered by the subscription.
    pub login: Option<Paid>,
    /// The user sends the requests to another address than the provider's.
    pub gateway: bool,
    /// Which subscription, in the words of the provider, such as "plus".
    pub kind: Option<String>,
    /// Only to compare accounts. Never written down or shown.
    pub email: Option<String>,
    pub windows: Vec<Window>,
    /// Only if there are some that can be used now.
    pub credits: Option<Credits>,
}

/// One model an agent offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// What the agent is started with, such as "opus".
    pub model: String,
    pub name: String,
    /// The full name behind a short one, if the agent says so.
    pub means: Option<String>,
    /// From little to much. Empty if there is nothing to choose.
    pub efforts: Vec<String>,
    /// The level it has without a choice. `None` if nobody says so.
    pub effort: Option<String>,
}

/// The models of an agent, in its order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offers {
    pub models: Vec<Offer>,
    /// What it takes by itself. Empty where it does not say so.
    pub own: AgentModel,
    /// The level in its own settings. It counts for every model that is chosen
    /// without one.
    pub effort: Option<String>,
}

impl Offers {
    fn find(&self, model: &str) -> Option<&Offer> {
        let is_meant = |offer: &&Offer| offer.means.as_deref() == Some(model);
        let mut all = self.models.iter();
        all.find(|offer| offer.model == model)
            .or_else(|| self.models.iter().find(is_meant))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Say(String),
    /// The answer to `Event::Asks`.
    Answer {
        id: String,
        allow: bool,
    },
    /// Ends the turn. The conversation can go on afterwards.
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// What to pass as `resume` later.
    Known(String),
    Text(String),
    Tool {
        id: String,
        name: String,
        about: String,
        display: Option<CommandDisplay>,
    },
    ToolEnded {
        id: String,
        outcome: Outcome,
        output: Option<CommandOutput>,
    },
    /// Only Codex asks here. Claude Code asks through a tool.
    Asks {
        id: String,
        name: String,
        about: String,
        display: Option<CommandDisplay>,
    },
    Used(Used),
    /// What it really works with, as far as it says so.
    Works(AgentModel),
    Limits {
        windows: Vec<Window>,
        /// `None` if it did not say anything about them.
        credits: Option<Option<Credits>>,
    },
    Ended(End),
}

/// What an agent has used since it last said so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Used {
    pub model: String,
    /// Nothing if the agent did not say it.
    pub tokens: Tokens,
    /// `None` if that could not be told.
    pub paid: Option<Paid>,
    /// Billionths of a dollar. Only with a key, and only if it is known.
    pub cost: Option<u64>,
    /// The whole conversation so far, for agents that go on counting in the
    /// next turn.
    pub total: Option<Tokens>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    Done,
    Stopped,
    Failed { code: &'static str, detail: String },
}

impl End {
    // A provider or agent error may quote the message or its authorization.
    fn without_details(self) -> Self {
        match self {
            Self::Failed { code, .. } => Self::failed(code, ""),
            other => other,
        }
    }

    fn failed(code: &'static str, detail: impl Into<String>) -> Self {
        End::Failed {
            code,
            detail: detail.into(),
        }
    }
}

/// A running agent. Dropping it ends the process.
pub struct Session {
    pub orders: mpsc::Sender<Order>,
    pub events: mpsc::Receiver<Event>,
}

pub async fn start(agent: Agent, start: Start) -> Result<Session> {
    match agent {
        Agent::Claude => claude::start(start, None),
        Agent::Codex => codex::start(start, None).await,
    }
}

pub(crate) async fn start_routed(agent: Agent, start: Start, home: CodexHome) -> Result<Session> {
    if home.agent != agent
        || start.model.model.as_ref() != Some(&home.model)
        || !start.model.is_valid()
        || start.model.effort.is_some()
        // Claude Code also accepts a path to somebody else's transcript.
        || start.resume.as_deref().is_some_and(|id| {
            id.is_empty() || id.starts_with('-') || id.len() > 256
                || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        })
    {
        return Err(EngineError::code("agent_model_invalid"));
    }
    let stopped = home.stopped.clone();
    tokio::select! {
        biased;
        () = stopped.cancelled() => Err(EngineError::code("cancelled")),
        session = async {
            match agent {
                Agent::Claude => claude::start(start, Some(home)),
                Agent::Codex => codex::start(start, Some(home)).await,
            }
        } => session.map_err(|error| EngineError::code(error.code)),
    }
}

/// A revoked ticket also stops writes to a blocked process. Dropping the
/// running future drops its Talking and closes the event channel.
async fn drive(stopped: Option<CancellationToken>, turn: impl Future<Output = ()>) {
    if let Some(stopped) = stopped {
        tokio::select! {
            biased;
            () = stopped.cancelled() => (),
            () = turn => (),
        }
    } else {
        turn.await;
    }
}

pub async fn account(agent: Agent, program: &Path, folder: &Path) -> Result<Account> {
    match agent {
        Agent::Claude => claude::plan(program, folder).await,
        Agent::Codex => codex::plan(program, folder).await,
    }
}

/// The models an agent offers, and what it takes by itself in this folder.
/// It is started for a moment, and no model hears of it.
pub async fn offers(agent: Agent, program: &Path, calm: &Path, project: &Path) -> Result<Offers> {
    match agent {
        Agent::Claude => claude::offers(program, calm, project).await,
        Agent::Codex => codex::offers(program, calm, project).await,
    }
}

/// Whether something has to be named to go on with a conversation. Without a
/// name, both programs keep the model of the conversation, and Codex keeps the
/// level, too: "what you take by yourself" would change nothing.
pub fn needs_names(agent: Agent, wanted: &AgentModel) -> bool {
    wanted.model.is_none() || (agent == Agent::Codex && wanted.effort.is_none())
}

/// The same choice with everything named that has to be. `None` if nobody knows
/// what the agent takes by itself.
pub fn by_name(agent: Agent, wanted: AgentModel, offers: &Offers) -> Option<AgentModel> {
    let model = wanted.model.or_else(|| offers.own.model.clone())?;
    let effort = match agent {
        // It begins each time with the level of its settings.
        Agent::Claude => wanted.effort,
        Agent::Codex => {
            let offer = offers.find(&model);
            let usual = || offer.and_then(|offer| offer.effort.clone());
            let effort = wanted.effort.or_else(|| offers.effort.clone());
            let effort = effort.or_else(usual);
            // Without any levels, there is nothing to keep.
            if effort.is_none() && offer.is_none_or(|offer| !offer.efforts.is_empty()) {
                return None;
            }
            effort
        }
    };
    let model = Some(model);
    Some(AgentModel { model, effort })
}

/// Long commands and answers are cut: this is shown in one or two lines.
fn brief(text: &str) -> String {
    const MOST: usize = 400;
    let text = text.trim();
    if text.chars().count() <= MOST {
        return text.to_owned();
    }
    let start: String = text.chars().take(MOST).collect();
    format!("{start}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(model: &str, effort: &str) -> AgentModel {
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        AgentModel {
            model: some(model),
            effort: some(effort),
        }
    }

    fn offer(model: &str, effort: Option<&str>) -> Offer {
        Offer {
            model: model.to_owned(),
            name: model.to_owned(),
            means: None,
            efforts: effort.map(str::to_owned).into_iter().collect(),
            effort: effort.map(str::to_owned),
        }
    }

    #[test]
    fn what_an_agent_takes_by_itself_gets_a_name() {
        let mut offers = Offers {
            models: vec![offer("a", Some("medium")), offer("plain", None)],
            own: chosen("a", "medium"),
            effort: None,
        };
        let codex = |wanted, offers: &Offers| by_name(Agent::Codex, wanted, offers);
        let own = codex(AgentModel::default(), &offers);
        assert_eq!(own, Some(chosen("a", "medium")));
        assert_eq!(codex(chosen("a", "low"), &offers), Some(chosen("a", "low")));
        assert_eq!(
            codex(chosen("plain", ""), &offers),
            Some(chosen("plain", ""))
        );
        // Nobody knows its level, and the last one would stay in silence.
        assert_eq!(codex(chosen("typed", ""), &offers), None);
        // The level in the settings of Codex counts for every model.
        offers.effort = Some("xhigh".into());
        assert_eq!(codex(chosen("a", ""), &offers), Some(chosen("a", "xhigh")));
        assert_eq!(
            codex(chosen("typed", ""), &offers),
            Some(chosen("typed", "xhigh"))
        );

        let claude = |wanted| by_name(Agent::Claude, wanted, &offers);
        assert_eq!(claude(AgentModel::default()), Some(chosen("a", "")));
        assert_eq!(
            by_name(Agent::Claude, AgentModel::default(), &Offers::default()),
            None
        );
        assert!(!needs_names(Agent::Claude, &chosen("a", "")));
        assert!(needs_names(Agent::Codex, &chosen("a", "")));
        assert!(needs_names(Agent::Claude, &chosen("", "high")));
    }
}
