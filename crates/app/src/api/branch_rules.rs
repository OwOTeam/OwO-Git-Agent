//! What GitHub demands of the branches of a project. Only reads.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use owo_git_engine::workspace::{BranchRules, ProtectedBranches, RulesAhead};
use serde::Deserialize;

use super::{App, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/github/branch-rules", get(rules))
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
