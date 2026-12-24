//! Remotes, and what branches have to do with them. Names contain slashes, so
//! they are part of the body and not of the address.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use owo_git_domain::remote::Remote;
use serde::Deserialize;

use super::forecast::Seen;
use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/remotes", get(remotes).post(create))
        .route("/projects/{id}/remotes/change", post(change))
        .route("/projects/{id}/remotes/remove", post(remove))
        .route("/projects/{id}/remotes/prune", post(prune))
        .route("/projects/{id}/branches/rename", post(rename_branch))
        .route("/projects/{id}/branches/upstream", post(set_upstream))
        .route(
            "/projects/{id}/branches/delete-remote",
            post(delete_remote_branch),
        )
}

async fn remotes(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Remote>> {
    reply(app.workspace.git(&id)?.remotes().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewRemote {
    name: String,
    url: String,
}

async fn create(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<NewRemote>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.create_remote(&body.name, &body.url).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoteChange {
    name: String,
    new_name: String,
    /// `None` leaves the address as it is.
    url: Option<String>,
}

async fn change(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<RemoteChange>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.change_remote(&body.name, &body.new_name, body.url.as_deref())
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
}

async fn remove(State(app): State<App>, Path(id): Path<String>, Json(body): Json<Named>) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.remove_remote(&body.name).await?;
    DONE
}

async fn prune(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<Named>,
) -> Done {
    let (git, _guard) = app.workspace.git_with_remote(&id).await?;
    git.is_still(seen.state()).await?;
    git.prune_remote(&body.name).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rename {
    name: String,
    new_name: String,
}

async fn rename_branch(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Rename>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.rename_branch(&body.name, &body.new_name).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Upstream {
    name: String,
    /// `None` cuts the connection.
    upstream: Option<String>,
}

async fn set_upstream(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Upstream>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.set_upstream(&body.name, body.upstream.as_deref())
        .await?;
    DONE
}

async fn delete_remote_branch(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<Named>,
) -> Done {
    let (git, _guard) = app.workspace.git_with_remote(&id).await?;
    git.is_still(seen.state()).await?;
    git.delete_remote_branch(&body.name).await?;
    DONE
}
