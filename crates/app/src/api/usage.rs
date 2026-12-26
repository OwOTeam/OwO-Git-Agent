//! What the models used and cost.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, put};
use owo_git_domain::prices::Price;
use owo_git_engine::error::EngineError;
use owo_git_engine::workspace::{DayView, ProjectTokens, Span, TalkUsageView, UsageView};
use owo_git_engine::zone::zone;
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/usage", get(usage))
        .route("/usage/day", get(usage_day))
        .route("/usage/price", put(set_price))
        .route("/usage/talks", get(talk_usage))
        .route("/projects/{id}/tokens", get(project_tokens))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UsageQuery {
    /// Up to and including today.
    days: i64,
    /// Minutes the clock of the user is ahead of UTC now.
    offset: i64,
    /// The name of its time zone, such as `Europe/Berlin`. With it, every day has
    /// the clock it had then.
    zone: Option<String>,
    /// What the agents used, instead of the models.
    #[serde(default)]
    agents: bool,
}

async fn usage(State(app): State<App>, Query(query): Query<UsageQuery>) -> Reply<UsageView> {
    let zone = zone(query.zone.as_deref(), query.offset)?;
    reply(app.workspace.usage(query.days, &zone, query.agents)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DayQuery {
    /// Such as `2026-12-24`.
    day: String,
    /// Both as above.
    offset: i64,
    zone: Option<String>,
    #[serde(default)]
    agents: bool,
}

async fn usage_day(State(app): State<App>, Query(query): Query<DayQuery>) -> Reply<DayView> {
    let zone = zone(query.zone.as_deref(), query.offset)?;
    let day = app.workspace.usage_day(&query.day, &zone, query.agents);
    reply(day.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PriceRequest {
    provider: String,
    model: String,
    /// Without it, the published price counts again.
    price: Option<Price>,
}

async fn set_price(State(app): State<App>, Json(body): Json<PriceRequest>) -> Done {
    app.workspace
        .set_price(&body.provider, &body.model, body.price)?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TalkQuery {
    /// Either so many days up to today, or one day.
    days: Option<i64>,
    day: Option<String>,
    offset: i64,
    zone: Option<String>,
}

async fn talk_usage(
    State(app): State<App>,
    Query(query): Query<TalkQuery>,
) -> Reply<TalkUsageView> {
    let span = match (query.days, query.day) {
        (Some(days), None) => Span::Days(days),
        (None, Some(day)) => Span::Day(day),
        _ => return Err(EngineError::new("bad_request", "days or day").into()),
    };
    let zone = zone(query.zone.as_deref(), query.offset)?;
    reply(app.workspace.talk_usage(span, zone).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokensQuery {
    offset: i64,
    zone: Option<String>,
}

async fn project_tokens(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<TokensQuery>,
) -> Reply<ProjectTokens> {
    let zone = zone(query.zone.as_deref(), query.offset)?;
    reply(app.workspace.project_tokens(&id, zone).await?)
}
