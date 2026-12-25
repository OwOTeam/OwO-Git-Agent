//! The line in which heavy work waits. It can be looked at and put in another
//! order. Nothing here starts a command: that does whoever has typed it.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use owo_git_engine::queue::View;
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/queue", get(look).put(change))
        .route("/queue/{number}/jump", post(jump))
        .route("/queue/{number}/cancel", post(cancel))
}

async fn look(State(app): State<App>) -> Reply<View> {
    reply(app.workspace.queue.view()?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QueueRequest {
    /// What runs goes on, but nothing new starts.
    paused: bool,
    /// So many may run side by side, if the computer can carry them.
    places: usize,
}

async fn change(State(app): State<App>, Json(body): Json<QueueRequest>) -> Done {
    app.workspace.queue.set(body.paused, body.places)?;
    DONE
}

async fn jump(State(app): State<App>, Path(number): Path<u64>) -> Done {
    app.workspace.queue.jump(number)?;
    DONE
}

async fn cancel(State(app): State<App>, Path(number): Path<u64>) -> Done {
    app.workspace.queue.cancel(number)?;
    DONE
}
