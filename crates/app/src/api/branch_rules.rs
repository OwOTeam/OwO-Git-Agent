//! What GitHub demands of the branches of a project. Only reads.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use owo_git_engine::workspace::{BranchRules, ProtectedBranches};
use serde::Deserialize;

use super::{App, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/github/branch-rules", get(rules))
        .route("/projects/{id}/github/protected-branches", get(protected))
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
