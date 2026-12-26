//! The directory of MCP servers, and newer versions of the ones from there.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_domain::mcp_market::Answers;
use owo_git_engine::workspace::{
    Addition, Agreement, MarketDetail, MarketPage, MarketShown, MarketUpdate, ServerView,
    UpdateShown, WayKind,
};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/mcp-market", get(search).put(agree))
        .route("/mcp-market/detail", get(detail))
        .route("/mcp-market/shown", post(shown))
        .route("/mcp-market/add", post(add))
        .route("/mcp-market/check", post(check))
        .route("/mcp-servers/{server}/update", get(newer).post(update))
        .route("/mcp-servers/{server}/update/shown", post(update_shown))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    /// Without it, nobody outside is asked.
    q: Option<String>,
}

async fn search(State(app): State<App>, Query(search): Query<Search>) -> Reply<MarketPage> {
    reply(app.workspace.mcp_market(search.q.as_deref()).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Consent {
    agreed: bool,
}

async fn agree(State(app): State<App>, Json(consent): Json<Consent>) -> Reply<MarketPage> {
    reply(app.workspace.agree_to_mcp_market(consent.agreed).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    name: String,
}

async fn detail(State(app): State<App>, Query(wanted): Query<Wanted>) -> Reply<MarketDetail> {
    reply(app.workspace.mcp_market_detail(&wanted.name).await?)
}

/// With what somebody has filled in so far.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filling {
    hash: String,
    way: WayKind,
    answers: Answers,
}

async fn shown(State(app): State<App>, Json(now): Json<Filling>) -> Reply<MarketShown> {
    let Filling { hash, way, answers } = now;
    reply(app.workspace.show_from_mcp_market(&hash, way, &answers)?)
}

async fn add(State(app): State<App>, Json(addition): Json<Addition>) -> Reply<ServerView> {
    reply(app.workspace.add_from_mcp_market(addition).await?)
}

async fn check(State(app): State<App>) -> Reply<Vec<ServerView>> {
    reply(app.workspace.check_mcp_market().await?)
}

async fn newer(State(app): State<App>, Path(server): Path<String>) -> Reply<MarketUpdate> {
    reply(app.workspace.mcp_market_update(&server).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FillingUpdate {
    hash: String,
    answers: Answers,
}

async fn update_shown(
    State(app): State<App>,
    Path(server): Path<String>,
    Json(FillingUpdate { hash, answers }): Json<FillingUpdate>,
) -> Reply<UpdateShown> {
    let shown = app
        .workspace
        .show_mcp_market_update(&server, &hash, answers);
    reply(shown.await?)
}

async fn update(
    State(app): State<App>,
    Path(server): Path<String>,
    Json(wish): Json<Agreement>,
) -> Reply<ServerView> {
    let updated = app.workspace.update_from_mcp_market(&server, wish).await?;
    reply(updated)
}
