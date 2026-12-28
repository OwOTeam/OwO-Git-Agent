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
use crate::workspace::CodexHome;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

pub async fn start(start: Start, home: Option<CodexHome>) -> Result<Session> {
    let mut command = command(&start.program, &start.folder, &start.pushing);
    guard(&mut command, &start);
    let stopped = home.as_ref().map(|one| one.stopped.clone());
    let routed = home.is_some();
    let mut server = Server::for_task(command, home).await?;
    let mut params = settings(&start);
    let paid = if routed {
        params["modelProvider"] = json!("owo_task");
        params["approvalsReviewer"] = json!("user");
        None
    } else {
        count::paid(&mut server).await
    };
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
    if routed {
        verify(&answer, &start.model, start.resume.as_deref())?;
    }
    let thread = answer["thread"]["id"].as_str().unwrap_or_default();
    if thread.is_empty() {
        return Err(EngineError::new("agent_failed", "no conversation"));
    }
    let works = AgentModel {
        model: answer["model"].as_str().map(str::to_owned),
        effort: answer["reasoningEffort"].as_str().map(str::to_owned),
    };
    let counter = if routed {
        Counter::default()
    } else {
        Counter::new(
            thread,
            &answer,
            paid,
            start.counted,
            start.beyond,
            start.credits,
        )
    };
    let run = Run::new(thread, counter, works, routed);
    let (orders, received) = mpsc::channel(8);
    let (sender, events) = mpsc::channel(64);
    tokio::spawn(super::drive(stopped, run.run(server, received, sender)));
    Ok(Session { orders, events })
}

/// Confirm before turn/start sends the user text. A resume must continue
/// that very thread, never whatever conversation the client last opened.
fn verify(answer: &Value, model: &AgentModel, resume: Option<&str>) -> Result<()> {
    let thread = &answer["thread"];
    if answer["modelProvider"] != "owo_task"
        || answer["model"].as_str() != model.model.as_deref()
        || thread
            .get("modelProvider")
            .is_some_and(|id| id != "owo_task")
        || resume.is_some_and(|id| thread["id"] != id)
    {
        return Err(EngineError::code("agent_model_refused"));
    }
    Ok(())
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
    async fn open(command: Command) -> Result<Self> {
        Self::for_task(command, None).await
    }

    async fn for_task(mut command: Command, home: Option<CodexHome>) -> Result<Self> {
        command.arg("app-server");
        let mut server = Server {
            talking: Talking::task(command, home)?,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_changed_model_provider_or_thread_before_a_turn() {
        let model = AgentModel {
            model: Some("selected".into()),
            effort: None,
        };
        let answer = json!({"model":"selected", "modelProvider":"owo_task",
            "thread":{"id":"a","modelProvider":"owo_task"}});
        assert!(verify(&answer, &model, None).is_ok());
        assert!(verify(&answer, &model, Some("a")).is_ok());
        assert!(verify(&answer, &model, Some("b")).is_err());
        for key in ["modelProvider", "model"] {
            let mut other = answer.clone();
            other[key] = json!("fallback");
            assert!(verify(&other, &model, None).is_err());
            other[key] = Value::Null;
            assert!(verify(&other, &model, Some("a")).is_err());
        }
        let mut other = answer;
        other["thread"]["modelProvider"] = json!("openai");
        assert!(verify(&other, &model, Some("a")).is_err());
    }
}
