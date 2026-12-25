//! Repositories inside of a project, each at the commit that the project notes.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use owo_git_domain::model::RepoEntry;
use owo_git_engine::workspace::{
    Advance, NewAddress, NewSubmodule, Newest, Offer, Parting, SubmoduleView, Turn, Updated, Walk,
    Wanted, Way,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::forecast::Seen;
use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/submodules", get(list))
        .route("/projects/{id}/submodules/update", post(update))
        .route("/projects/{id}/submodules/turns", get(turns))
        .route("/projects/{id}/submodules/commits", get(commits))
        .route("/projects/{id}/submodules/add", post(add))
        .route("/projects/{id}/submodules/open", post(open))
        .route("/projects/{id}/submodules/address", put(redirect))
        .route("/projects/{id}/submodules/address/look", post(offer))
        .route("/projects/{id}/submodules/newest", post(newest))
        .route("/projects/{id}/submodules/advance", post(advance))
        .route("/projects/{id}/submodules/farewell", get(farewell))
        .route("/projects/{id}/submodules/remove", post(remove))
}

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<SubmoduleView>> {
    reply(app.workspace.submodules(&id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateRequest {
    submodules: Vec<Wanted>,
}

async fn update(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<UpdateRequest>,
) -> Reply<Vec<Updated>> {
    reply(
        app.workspace
            .update_submodules(&id, &body.submodules)
            .await?,
    )
}

/// What a commit would move away from newer commits.
async fn turns(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Turn>> {
    reply(app.workspace.turns(&id).await?)
}

/// What lies between two commits of a submodule.
async fn commits(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(way): Query<Way>,
) -> Reply<Walk> {
    reply(app.workspace.submodule_walk(&id, &way).await?)
}

async fn add(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewSubmodule>,
) -> Reply<Value> {
    let path = app.workspace.add_submodule(&id, &new).await?;
    reply(json!({ "path": path }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Typed {
    url: String,
    /// For a submodule that is there already.
    #[serde(default)]
    path: Option<String>,
}

/// Where an address leads. Contacts nobody. It can hold a password by mistake,
/// so it does not belong into the address of a request.
async fn offer(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(typed): Json<Typed>,
) -> Reply<Offer> {
    let path = typed.path.as_deref();
    reply(app.workspace.offer_address(&id, &typed.url, path).await?)
}

async fn redirect(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewAddress>,
) -> Done {
    app.workspace.change_address(&id, &new).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    path: String,
    /// The server that the user has seen.
    url: String,
}

async fn newest(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(asked): Json<Asked>,
) -> Reply<Newest> {
    let newest = app.workspace.newest_of(&id, &asked.path, &asked.url);
    reply(newest.await?)
}

async fn advance(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(wanted): Json<Advance>,
) -> Reply<Value> {
    let kept = app.workspace.advance_submodule(&id, &wanted).await?;
    reply(json!({ "kept": kept }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct One {
    path: String,
}

/// Puts it on the list of projects.
async fn open(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(one): Json<One>,
) -> Reply<RepoEntry> {
    reply(app.workspace.open_submodule(&id, &one.path).await?)
}

/// What would be gone. Changes nothing.
async fn farewell(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(one): Query<One>,
) -> Reply<Parting> {
    reply(app.workspace.before_dropping(&id, &one.path).await?)
}

async fn remove(
    State(app): State<App>,
    Path(id): Path<String>,
    seen: Seen,
    Json(one): Json<One>,
) -> Done {
    app.workspace
        .drop_submodule(&id, &one.path, seen.state())
        .await?;
    DONE
}
