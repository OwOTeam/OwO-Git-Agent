//! Merging, rebasing and the conflicts on the way.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_domain::advice::Strategy;
use owo_git_domain::diff::FileDiff;
use owo_git_engine::EngineError;
use owo_git_engine::git::{
    ConflictFile, ConflictOverview, Decision, Integration, IntegrationPreview, OperationStep,
    Resolution, WholeFile,
};
use owo_git_engine::workspace::{Plan, RulesAfter};
use serde::Deserialize;
use serde_json::{Value, json};

use super::forecast::Seen;
use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/integrate", get(preview).post(integrate))
        .route("/projects/{id}/integrate/diff", get(merge_diff))
        .route("/projects/{id}/integrate/rules", get(rules))
        .route("/projects/{id}/operation", post(step))
        .route("/projects/{id}/conflicts", get(conflicts))
        .route("/projects/{id}/conflicts/file", get(conflict_file))
        .route("/projects/{id}/conflicts/resolve", post(resolve))
        .route("/projects/{id}/conflicts/reopen", post(reopen))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewQuery {
    source: String,
}

async fn preview(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<PreviewQuery>,
) -> Reply<IntegrationPreview> {
    reply(app.workspace.git(&id)?.preview(&query.source).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MergeFile {
    source: String,
    path: String,
    old_path: Option<String>,
}

async fn merge_diff(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Query(query): Query<MergeFile>,
) -> Reply<FileDiff> {
    let git = app.workspace.git(&id)?;
    git.is_still(seen.state()).await?;
    reply(
        git.merge_diff(&query.source, &query.path, query.old_path.as_deref())
            .await?,
    )
}

/// Asks GitHub, so it can take longer than the preview.
async fn rules(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<PreviewQuery>,
) -> Reply<Option<RulesAfter>> {
    reply(app.workspace.rules_after(&id, &query.source).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntegrateRequest {
    source: String,
    strategy: Strategy,
    #[serde(default)]
    autostash: bool,
}

async fn integrate(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<IntegrateRequest>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    let result = git.integrate(&body.source, body.strategy, body.autostash);
    result_reply(result.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepRequest {
    step: OperationStep,
    message: Option<String>,
    decision: Option<Decision>,
    #[serde(default)]
    accepted: Vec<String>,
}

async fn step(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<StepRequest>,
) -> Reply<Value> {
    let plan = Plan::Step {
        step: body.step,
        message: body.message,
        decision: body.decision,
    };
    result_reply(
        app.workspace
            .step(&id, &plan, seen.state(), &body.accepted)
            .await?,
    )
}

pub fn result_reply(result: Integration) -> Reply<Value> {
    reply(json!({ "result": result }))
}

async fn conflicts(State(app): State<App>, Path(id): Path<String>) -> Reply<ConflictOverview> {
    reply(app.workspace.git(&id)?.conflicts().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileQuery {
    path: String,
}

async fn conflict_file(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> Reply<ConflictFile> {
    reply(app.workspace.git(&id)?.conflict_file(&query.path).await?)
}

/// Either `whole` or `resolution`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResolveRequest {
    path: String,
    whole: Option<WholeFile>,
    /// The text the user saw, for `whole`.
    version: Option<String>,
    resolution: Option<Resolution>,
}

async fn resolve(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<ResolveRequest>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    match (body.whole, body.resolution) {
        (Some(whole), None) => {
            let version = body.version.as_deref();
            git.resolve_whole(&body.path, whole, version).await?;
        }
        (None, Some(resolution)) => git.resolve_file(&body.path, &resolution).await?,
        _ => return Err(EngineError::code("bad_request").into()),
    }
    DONE
}

async fn reopen(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<FileQuery>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.reopen_conflict(&body.path).await?;
    DONE
}
