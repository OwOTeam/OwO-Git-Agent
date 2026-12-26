//! Following agents that the user has started elsewhere (ADR-0060): what their
//! hooks say, the switch for each hook, and the projects the user follows.

use axum::Router;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::{get, post, put};
use owo_git_domain::board::Agent;
use owo_git_domain::follow::Step;
use owo_git_engine::EngineError;
use owo_git_engine::follow::NewsView;
use owo_git_engine::workspace::{AgentHook, Heard, HooksView, ProjectLamp};
use serde::{Deserialize, Serialize};

use super::mcp::bearer;
use super::{App, DONE, Done, Json, Reply, reply};

/// Bytes. A step has no words, only a few names of files.
const MOST: usize = 512 * 1024;

/// Checks a key of its own, which opens nothing else.
pub fn steps() -> Router<App> {
    Router::new()
        .route("/agents/steps", post(step))
        .layer(DefaultBodyLimit::max(MOST))
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/agents/hooks", get(hooks))
        .route("/agents/hooks/setup", get(setup))
        .route("/agents/{agent}/hook", put(set_hook))
        .route("/agents/news", get(news))
        .route("/agents/lamps", get(lamps))
        .route("/projects/{id}/follow", put(follow))
        .route(
            "/projects/{id}/board/desks/{agent}/{actor}/answered",
            post(answered),
        )
}

/// The program of the hook does not look at the answer.
async fn step(State(app): State<App>, headers: HeaderMap, Json(step): Json<Step>) -> Done {
    let key = bearer(&headers).unwrap_or_default();
    match app.workspace.hear_step(key, step).await {
        Heard::Stranger => Err(EngineError::code("signed_out").into()),
        Heard::Kept | Heard::Dropped => DONE,
    }
}

async fn hooks(State(app): State<App>) -> Reply<HooksView> {
    let program = std::env::current_exe().map_err(EngineError::from)?;
    reply(app.workspace.agent_hooks(&program)?)
}

/// Starts both agents for a moment, to ask for their versions. So only the page
/// where hooks are switched on wants this.
async fn setup(State(app): State<App>) -> Reply<Vec<AgentHook>> {
    let program = std::env::current_exe().map_err(EngineError::from)?;
    reply(app.workspace.hook_setup(&program).await?)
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
    app.workspace.set_agent_hook(agent, program).await?;
    DONE
}

async fn follow(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(switch): Json<Switch>,
) -> Done {
    app.workspace.follow(&id, switch.on).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Last {
    after: Option<u64>,
}

/// With the last known number, it answers as soon as an agent has made a step,
/// or after half a minute.
async fn news(State(app): State<App>, Query(last): Query<Last>) -> Reply<NewsView> {
    reply(app.workspace.follow_news(last.after).await)
}

async fn lamps(State(app): State<App>) -> Reply<Vec<ProjectLamp>> {
    reply(app.workspace.lamps().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    /// Since when it was shown, in seconds since 1970.
    since: i64,
}

#[derive(Serialize)]
struct Answered {
    /// `false` if it did not wait any more.
    answered: bool,
}

async fn answered(
    State(app): State<App>,
    Path((id, agent, actor)): Path<(String, Agent, String)>,
    Json(question): Json<Question>,
) -> Reply<Answered> {
    let answered = app
        .workspace
        .was_answered(&id, agent, &actor, question.since)?;
    reply(Answered { answered })
}
