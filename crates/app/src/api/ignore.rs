//! Ignored files, and the rules behind them.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_domain::ignore::Reason;
use owo_git_engine::git::{IgnoreRules, Ignored, RuleChoice, RulePlace, RuleTrial};
use serde::{Deserialize, Serialize};

use super::{App, DONE, Done, Json, Reply, reply};

/// Files in one list. Nobody reads more, and the rest is counted.
const MOST_FILES: usize = 2000;
/// Files that a change of the rules names.
const MOST_AFFECTED: usize = 200;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/ignore", get(rules).put(save))
        .route("/projects/{id}/ignore/files", get(files))
        .route("/projects/{id}/ignore/reason", get(reason))
        .route("/projects/{id}/ignore/choices", get(choices))
        .route("/projects/{id}/ignore/trial", post(trial))
        .route("/projects/{id}/ignore/untrack", post(untrack))
}

async fn rules(State(app): State<App>, Path(id): Path<String>) -> Reply<IgnoreRules> {
    reply(app.workspace.git(&id)?.ignore_rules(MOST_FILES).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderQuery {
    #[serde(default)]
    folder: String,
}

async fn files(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FolderQuery>,
) -> Reply<Ignored> {
    let git = app.workspace.git(&id)?;
    reply(match query.folder.as_str() {
        "" => git.ignored(MOST_FILES).await?,
        folder => git.ignored_in(folder, MOST_FILES).await?,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileQuery {
    path: String,
}

#[derive(Serialize)]
struct ReasonReply {
    reason: Option<Reason>,
}

async fn reason(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> Reply<ReasonReply> {
    let reason = app.workspace.git(&id)?.ignore_reason(&query.path).await?;
    reply(ReasonReply { reason })
}

async fn choices(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> Reply<Vec<RuleChoice>> {
    reply(app.workspace.git(&id)?.rule_choices(&query.path).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrialRequest {
    place: RulePlace,
    path: String,
    text: String,
}

/// Changes nothing.
async fn trial(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<TrialRequest>,
) -> Reply<RuleTrial> {
    let git = app.workspace.git(&id)?;
    let trial = git.try_rules(body.place, &body.path, &body.text, MOST_AFFECTED);
    reply(trial.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveRequest {
    place: RulePlace,
    path: String,
    /// What the user saw.
    old: String,
    new: String,
}

async fn save(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<SaveRequest>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.save_rules(body.place, &body.path, &body.old, &body.new)
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UntrackRequest {
    paths: Vec<String>,
    /// Only says what would happen.
    dry: bool,
}

#[derive(Serialize)]
struct Untracked {
    paths: Vec<String>,
}

async fn untrack(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<UntrackRequest>,
) -> Reply<Untracked> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    let paths = git.stop_tracking(&body.paths, body.dry).await?;
    reply(Untracked { paths })
}
