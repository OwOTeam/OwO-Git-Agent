//! Skills of AI agents, installed and in the registry.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use owo_git_engine::skills::{MarketSkill, MarketSkillDetail, SkillChange, SkillList, SkillText};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/skills", get(list))
        .route("/skills/{id}", get(text))
        .route("/skill-states", put(change))
        .route("/skill-market", get(search))
        .route("/skill-market/detail", get(detail))
        .route("/skill-market/install", post(install))
}

/// Without a project, the skills for all projects.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    project: Option<String>,
}

async fn list(State(app): State<App>, Query(place): Query<Place>) -> Reply<SkillList> {
    reply(app.workspace.skills(place.project.as_deref()).await?)
}

async fn text(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(place): Query<Place>,
) -> Reply<SkillText> {
    let project = place.project.as_deref();
    reply(app.workspace.skill_text(project, &id).await?)
}

async fn change(
    State(app): State<App>,
    Query(place): Query<Place>,
    Json(change): Json<SkillChange>,
) -> Reply<SkillList> {
    let project = place.project.as_deref();
    reply(app.workspace.change_skill(project, change).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    q: String,
}

async fn search(State(app): State<App>, Query(search): Query<Search>) -> Reply<Vec<MarketSkill>> {
    reply(app.workspace.search_skills(&search.q).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    id: String,
}

async fn detail(State(app): State<App>, Query(wanted): Query<Wanted>) -> Reply<MarketSkillDetail> {
    reply(app.workspace.market_skill(&wanted.id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Install {
    id: String,
    /// From the detail the user has seen.
    hash: String,
    agents: Vec<String>,
}

async fn install(
    State(app): State<App>,
    Query(place): Query<Place>,
    Json(body): Json<Install>,
) -> Reply<SkillList> {
    let project = place.project.as_deref();
    let list = app
        .workspace
        .install_skill(project, &body.id, &body.hash, body.agents);
    reply(list.await?)
}
