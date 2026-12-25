//! Tags, and the signatures of tags and commits.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_domain::signature::{Signature, Tag};
use owo_git_engine::EngineError;
use owo_git_engine::git::NewTag;
use owo_git_engine::github::Verdict;
use owo_git_engine::workspace::ServerTags;
use serde::Deserialize;
use serde_json::{Value, json};

use super::forecast::Seen;
use super::{ApiError, App, DONE, Done, Json, Reply, reply};

/// One page of the history.
const MOST: usize = 200;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/tags", get(tags).post(create))
        .route("/projects/{id}/tags/remote", get(remote_tags))
        .route("/projects/{id}/tags/sign", post(sign))
        .route("/projects/{id}/tags/delete", post(delete_tag))
        .route("/projects/{id}/tags/restore", post(restore))
        .route("/projects/{id}/tags/push", post(push))
        .route("/projects/{id}/tags/fetch", post(fetch))
        .route("/projects/{id}/signatures", get(signatures))
        .route("/projects/{id}/signatures/github", get(verdicts))
}

async fn tags(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Tag>> {
    reply(app.workspace.git(&id)?.tags().await?)
}

async fn create(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(tag): Json<NewTag>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.create_tag(&tag).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    /// The main one if none is named.
    remote: Option<String>,
}

async fn remote_tags(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<Which>,
) -> Reply<ServerTags> {
    let found = app.workspace.server_tags(&id, query.remote.as_deref());
    reply(found.await?)
}

/// Not in the path, because names of tags contain slashes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TagName {
    name: String,
}

async fn sign(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<TagName>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.sign_tag(&body.name).await?;
    DONE
}

async fn delete_tag(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<TagName>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    let object = git.delete_tag(&body.name).await?;
    reply(json!({ "name": body.name, "id": object }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeletedTag {
    name: String,
    id: String,
}

async fn restore(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<DeletedTag>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.restore_tag(&body.name, &body.id).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PushTags {
    names: Vec<String>,
    #[serde(default)]
    remote: Option<String>,
    /// The user has seen the warning.
    #[serde(default)]
    allow_unsigned: bool,
    #[serde(default)]
    accepted: Vec<String>,
}

async fn push(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<PushTags>,
) -> Done {
    app.workspace
        .push_tags(
            &id,
            &body.names,
            body.remote.as_deref(),
            body.allow_unsigned,
            &body.accepted,
            seen.state(),
        )
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FetchTags {
    names: Vec<String>,
    #[serde(default)]
    remote: Option<String>,
}

async fn fetch(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<FetchTags>,
) -> Done {
    app.workspace
        .fetch_tags(&id, &body.names, body.remote.as_deref(), seen.state())
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Objects {
    /// Ids of commits and tags, separated by commas.
    ids: String,
}

impl Objects {
    fn list(&self) -> Result<Vec<String>, ApiError> {
        let ids = self.ids.split(',').filter(|id| !id.is_empty());
        let ids: Vec<String> = ids.map(str::to_owned).collect();
        if ids.len() > MOST {
            return Err(EngineError::new("bad_request", format!("ids: at most {MOST}")).into());
        }
        Ok(ids)
    }
}

async fn signatures(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(objects): Query<Objects>,
) -> Reply<Vec<Signature>> {
    reply(app.workspace.signatures(&id, &objects.list()?).await?)
}

async fn verdicts(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(objects): Query<Objects>,
) -> Reply<Vec<Verdict>> {
    reply(app.workspace.github_verdicts(&id, &objects.list()?).await?)
}
