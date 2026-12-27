//! Lines with Git that the hook of an agent holds (ADR-0072): the hook asks,
//! the user has a switch for each project, and sees what ran without a question.
//! The answer itself comes through `/agents/requests/{id}`, like all others.

use axum::Router;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::HeaderMap;
use axum::routing::{get, post, put};
use owo_git_domain::board::Agent;
use owo_git_domain::hold::Held;
use owo_git_engine::EngineError;
use owo_git_engine::hold::{Answer, Proof, Seen};
use owo_git_engine::workspace::MissedView;
use serde::Deserialize;

use super::mcp::bearer;
use super::{App, DONE, Done, Json, Reply, reply};

/// Where the hook asks, and waits. If it goes, nobody waits for the answer.
pub const HOLDS: &str = "/api/v1/agents/holds";
/// Bytes. A line can have a whole file in it.
const MOST: usize = 4 * 1024 * 1024;

/// Checks a key of its own, which opens nothing else.
pub fn holds() -> Router<App> {
    Router::new()
        .route("/agents/holds", get(prove).post(hold_line))
        .layer(DefaultBodyLimit::max(MOST))
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/agents/missed", get(missed))
        .route("/agents/missed/seen", post(forget))
        .route("/agents/{agent}/hold", put(set_hook))
        .route("/projects/{id}/hold", put(hold))
}

/// Before a hook says anything, it wants to know that this is the service.
async fn prove(State(app): State<App>, headers: HeaderMap) -> Reply<Proof> {
    let key = bearer(&headers).unwrap_or_default();
    reply(app.workspace.prove(key)?)
}

async fn hold_line(
    State(app): State<App>,
    headers: HeaderMap,
    Json(held): Json<Held>,
) -> Reply<Answer> {
    let key = bearer(&headers).unwrap_or_default();
    reply(app.workspace.hold_line(key, held).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Switch {
    on: bool,
}

async fn set_hook(
    State(app): State<App>,
    Path(agent): Path<Agent>,
    Json(switch): Json<Switch>,
) -> Done {
    let program = std::env::current_exe().map_err(EngineError::from)?;
    let program = switch.on.then_some(program.as_path());
    app.workspace.set_hold_hook(agent, program).await?;
    DONE
}

async fn hold(State(app): State<App>, Path(id): Path<String>, Json(switch): Json<Switch>) -> Done {
    app.workspace.hold(&id, switch.on)?;
    DONE
}

async fn missed(State(app): State<App>) -> Reply<Vec<MissedView>> {
    reply(app.workspace.missed_lines())
}

async fn forget(State(app): State<App>, Json(seen): Json<Seen>) -> Done {
    app.workspace.forget_missed(seen)?;
    DONE
}
