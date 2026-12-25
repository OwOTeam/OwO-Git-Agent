//! Several folders of one repository.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use owo_git_domain::model::RepoEntry;
use owo_git_engine::workspace::{Farewell, NewTree, Oblivion, TreeSize, TreeView};
use serde::Deserialize;
use serde_json::{Value, json};

use super::forecast::Seen;
use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/trees", get(list).post(add))
        .route("/projects/{id}/trees/suggestion", get(suggest))
        .route("/projects/{id}/trees/forget", post(forget))
        .route("/projects/{id}/trees/forget/look", post(before_forgetting))
        .route("/projects/{id}/trees/{tree}/size", get(size))
        .route("/projects/{id}/trees/{tree}/farewell", get(farewell))
        .route("/projects/{id}/trees/{tree}/delete", post(remove))
        .route("/projects/{id}/trees/{tree}/lock", put(lock))
}

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<TreeView>> {
    reply(app.workspace.trees(&id).await?)
}

async fn add(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewTree>,
) -> Reply<RepoEntry> {
    reply(app.workspace.add_tree(&id, &new).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    branch: String,
}

async fn suggest(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(wanted): Query<Wanted>,
) -> Reply<Value> {
    let folder = app.workspace.suggest_tree(&id, &wanted.branch).await?;
    reply(json!({ "folder": folder }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Gone {
    trees: Vec<String>,
}

/// What would be gone for good. Changes nothing.
async fn before_forgetting(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(gone): Json<Gone>,
) -> Reply<Oblivion> {
    reply(app.workspace.before_forgetting(&id, &gone.trees).await?)
}

async fn forget(
    State(app): State<App>,
    Path(id): Path<String>,
    seen: Seen,
    Json(gone): Json<Gone>,
) -> Done {
    app.workspace
        .forget_trees(&id, &gone.trees, seen.state())
        .await?;
    DONE
}

async fn size(State(app): State<App>, Path((id, tree)): Path<(String, String)>) -> Reply<TreeSize> {
    reply(app.workspace.tree_size(&id, &tree).await?)
}

/// What would be gone. Changes nothing.
async fn farewell(
    State(app): State<App>,
    Path((id, tree)): Path<(String, String)>,
) -> Reply<Farewell> {
    reply(app.workspace.before_removing(&id, &tree).await?)
}

async fn remove(
    State(app): State<App>,
    Path((id, tree)): Path<(String, String)>,
    seen: Seen,
) -> Done {
    app.workspace.remove_tree(&id, &tree, seen.state()).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LockRequest {
    /// `None` takes the lock away. The reason can be empty.
    reason: Option<String>,
}

async fn lock(
    State(app): State<App>,
    Path((id, tree)): Path<(String, String)>,
    Json(body): Json<LockRequest>,
) -> Done {
    app.workspace
        .lock_tree(&id, &tree, body.reason.as_deref())
        .await?;
    DONE
}
