//! Codex through `codex app-server`: JSON-RPC, one message for each line.

mod copy;
mod count;
mod limits;
mod models;
mod reading;
mod turn;

use std::path::Path;
use std::time::Duration;

use owo_git_domain::agent_model::{AgentModel, is_named};
use owo_git_domain::task::Permission;
use owo_git_domain::usage::Paid;
use serde_json::{Value, json};
use tokio::process::Command;
use tokio::sync::mpsc;

pub(super) use self::copy::{answer, configure};
use self::count::Counter;
use self::limits::{all_windows, credits};
pub use self::models::offers;
use self::turn::Run;
use super::process::{Pushing, Talking, command, guard};
use super::{Account, Session, Start};
use crate::error::{EngineError, Result};

const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

pub async fn start(start: Start) -> Result<Session> {
    let mut command = command(&start.program, &start.folder, &start.pushing);
    guard(&mut command, &start);
    let mut server = Server::open(command).await?;
    let paid = count::paid(&mut server).await;
    let mut params = settings(&start);
    let method = match &start.resume {
        Some(thread) => {
            params["threadId"] = json!(thread);
            params["excludeTurns"] = json!(true);
            "thread/resume"
        }
        None => "thread/start",
    };
    let answer = server.call(method, params).await;
    let answer = answer.map_err(|error| start.names_model(error))?;
    let thread = answer["thread"]["id"].as_str().unwrap_or_default();
    if thread.is_empty() {
        return Err(EngineError::new("agent_failed", "no conversation"));
    }
    let works = AgentModel {
        model: answer["model"].as_str().map(str::to_owned),
        effort: answer["reasoningEffort"].as_str().map(str::to_owned),
    };
    let counter = Counter::new(
        thread,
        &answer,
        paid,
        start.counted,
        start.beyond,
        start.credits,
    );
    let run = Run::new(thread, counter, works);
    let (orders, received) = mpsc::channel(8);
    let (sender, events) = mpsc::channel(64);
    tokio::spawn(run.run(server, received, sender));
    Ok(Session { orders, events })
}

fn settings(start: &Start) -> Value {
    let (sandbox, approval, reviewer) = match start.permission {
        Permission::Plan => ("read-only", "never", "user"),
        Permission::Manual => ("read-only", "on-request", "user"),
        Permission::Auto => ("workspace-write", "on-request", "auto_review"),
        Permission::Full => ("danger-full-access", "never", "user"),
    };
    let mut settings = json!({
        "cwd": start.folder,
        "model": start.model.model,
        "sandbox": sandbox,
        "approvalPolicy": approval,
        "approvalsReviewer": reviewer,
        // Next to the servers of the user, which stay.
        "config": { "mcp_servers.owo": {
            "url": start.tools.url,
            "http_headers": { "Authorization": format!("Bearer {}", start.tools.token) },
        } },
    });
    if let Some(effort) = &start.model.effort {
        settings["config"]["model_reasoning_effort"] = json!(effort);
    }
    settings
}

impl Start {
    /// A refusal to begin that is about the chosen model or its level.
    fn names_model(&self, error: EngineError) -> EngineError {
        let AgentModel { model, effort } = &self.model;
        let mut chosen = [model, effort].into_iter().flatten();
        if error.code == "agent_failed" && chosen.any(|name| is_named(&error.detail, name)) {
            return EngineError::new("agent_model_refused", error.detail);
        }
        error
    }
}

/// Whether somebody is signed in, and what is left of the subscription.
pub async fn plan(program: &Path, folder: &Path) -> Result<Account> {
    let mut server = Server::open(command(program, folder, &Pushing::Allowed)).await?;
    let answer = server.call("account/read", json!({})).await?;
    let account = &answer["account"];
    let way = account["type"].as_str();
    let subscription = way == Some("chatgpt");
    let told = |name: &str| {
        let value = account[name].as_str().filter(|_| subscription);
        value.map(str::to_owned)
    };
    let limits = if subscription {
        server.call("account/rateLimits/read", json!({})).await?
    } else {
        Value::Null
    };
    Ok(Account {
        signed_in: way.is_some(),
        login: match way {
            Some("apiKey") => Some(Paid::Key),
            Some("chatgpt") => Some(Paid::Plan),
            _ => None,
        },
        subscription,
        gateway: false,
        kind: told("planType"),
        email: told("email"),
        windows: all_windows(&limits),
        credits: credits(&limits["rateLimits"]),
    })
}

struct Server {
    talking: Talking,
    last_id: u64,
}

impl Server {
    async fn open(mut command: Command) -> Result<Self> {
        command.arg("app-server");
        let mut server = Server {
            talking: Talking::start(command)?,
            last_id: 0,
        };
        let client = json!({
            "name": "owo_git_agent",
            "title": "OwO! Git Agent",
            "version": env!("CARGO_PKG_VERSION"),
        });
        server
            .call("initialize", json!({ "clientInfo": client }))
            .await?;
        server.send(&json!({ "method": "initialized" })).await?;
        Ok(server)
    }

    async fn send(&mut self, message: &Value) -> Result<()> {
        self.talking.send(message).await
    }

    async fn ask(&mut self, method: &str, params: Value) -> Result<u64> {
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({ "id": id, "method": method, "params": params }))
            .await?;
        Ok(id)
    }

    /// Asks and waits. Only while no turn is running: what else comes is lost.
    async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.ask(method, params).await?;
        let answer = async {
            while let Some(mut message) = self.talking.next().await {
                if message["id"] == id && message["method"].is_null() {
                    let error = message["error"]["message"].as_str();
                    return match error {
                        Some(error) => Err(EngineError::new("agent_failed", error)),
                        None => Ok(message["result"].take()),
                    };
                }
            }
            let words = self.talking.last_words().await;
            Err(EngineError::new("agent_failed", words))
        };
        let answer = tokio::time::timeout(ANSWER_TIMEOUT, answer).await;
        answer.map_err(|_| EngineError::new("agent_failed", format!("{method}: no answer")))?
    }
}
