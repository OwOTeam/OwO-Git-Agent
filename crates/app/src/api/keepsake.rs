//! What stays in the window of a star for this program.

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use owo_git_engine::workspace::{KeepsakeView, Thanks};
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new().route("/keepsake", get(read).put(put_away).post(had_star))
}

async fn read(State(app): State<App>) -> Reply<KeepsakeView> {
    reply(app.workspace.keepsake()?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wish {
    put_away: bool,
}

async fn put_away(State(app): State<App>, Json(body): Json<Wish>) -> Done {
    app.workspace.put_keepsake_away(body.put_away)?;
    DONE
}

/// The user has given one on the page of GitHub, and says so.
async fn had_star(State(app): State<App>) -> Reply<Thanks> {
    reply(app.workspace.had_star())
}
