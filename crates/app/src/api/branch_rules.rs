//! What GitHub demands of the branches of a project, and changing it.

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use owo_git_engine::workspace::{
    BranchRules, ProtectedBranches, RulesAhead, RulesDone, RulesForm, RulesPlan, RulesPreview,
};
use serde::Deserialize;

use super::{App, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/github/branch-rules", get(rules))
        .route("/projects/{id}/github/branch-rules/form", get(form))
        .route("/projects/{id}/github/branch-rules/preview", post(preview))
        .route("/projects/{id}/github/branch-rules/change", post(change))
        .route("/projects/{id}/github/protected-branches", get(protected))
        .route("/projects/{id}/github/pulls/{number}/rules", get(of_pull))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BranchQuery {
    branch: String,
}

async fn rules(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<BranchQuery>,
) -> Reply<BranchRules> {
    reply(app.workspace.branch_rules(&id, &query.branch).await?)
}

async fn protected(State(app): State<App>, Path(id): Path<String>) -> Reply<ProtectedBranches> {
    reply(app.workspace.protected_branches(&id).await?)
}

/// Which rules keep GitHub from merging a pull request.
async fn of_pull(
    State(app): State<App>,
    Path((id, number)): Path<(String, u64)>,
) -> Reply<RulesAhead> {
    reply(app.workspace.rules_of_pull(&id, number).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormQuery {
    branch: String,
    /// Number of the ruleset to change. Without it, for a new one.
    set: Option<u64>,
}

async fn form(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FormQuery>,
) -> Reply<RulesForm> {
    let form = app.workspace.rules_form(&id, &query.branch, query.set);
    reply(form.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    branch: String,
    plan: RulesPlan,
}

/// Changes nothing on GitHub.
async fn preview(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(wanted): Json<Wanted>,
) -> Reply<RulesPreview> {
    let shown = app
        .workspace
        .preview_rules(&id, &wanted.branch, &wanted.plan);
    reply(shown.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Agreed {
    branch: String,
    plan: RulesPlan,
    /// From the preview that the user has agreed to.
    seen: String,
}

async fn change(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(agreed): Json<Agreed>,
) -> Reply<RulesDone> {
    let Agreed { branch, plan, seen } = agreed;
    let done = app.workspace.change_rules(&id, &branch, &plan, &seen);
    reply(done.await?)
}
