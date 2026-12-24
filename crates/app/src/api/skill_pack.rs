//! The skill that comes with this program.

use axum::Router;
use axum::extract::{Query, State};
use axum::routing::{get, post};
use owo_git_engine::skills::{Pack, PackOrder};
use owo_git_engine::workspace::{PackCheck, PackDone};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/skill-pack", get(view).put(install))
        .route("/skill-pack/remove", post(remove))
        .route("/skill-pack/check", post(check))
}

/// Without a project, the folders that count for all of them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    project: Option<String>,
}

async fn view(State(app): State<App>, Query(place): Query<Place>) -> Reply<Pack> {
    reply(app.workspace.skill_pack(place.project.as_deref()).await?)
}

async fn install(
    State(app): State<App>,
    Query(place): Query<Place>,
    Json(order): Json<PackOrder>,
) -> Reply<PackDone> {
    let project = place.project.as_deref();
    reply(app.workspace.install_skill_pack(project, order).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    folders: Vec<String>,
}

async fn remove(
    State(app): State<App>,
    Query(place): Query<Place>,
    Json(body): Json<Remove>,
) -> Reply<PackDone> {
    let project = place.project.as_deref();
    let done = app.workspace.remove_skill_pack(project, body.folders);
    reply(done.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opened {
    project: String,
}

/// When a project is opened: updates old copies, and says whether to ask.
async fn check(State(app): State<App>, Query(opened): Query<Opened>) -> Reply<PackCheck> {
    reply(app.workspace.check_skill_pack(&opened.project).await?)
}
