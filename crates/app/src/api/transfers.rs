//! What is being fetched, pulled and pushed right now. The page asks again and
//! again while something is going on.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use owo_git_engine::workspace::TransferView;

use super::{App, DONE, Done, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/transfers", get(look))
        .route("/transfers/{number}/stop", post(stop))
}

async fn look(State(app): State<App>) -> Reply<Vec<TransferView>> {
    reply(app.workspace.transfers())
}

/// Only asks for it. The operation itself says how it ended.
async fn stop(State(app): State<App>, Path(number): Path<u64>) -> Done {
    app.workspace.stop_transfer(number)?;
    DONE
}
