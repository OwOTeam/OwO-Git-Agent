//! The program itself: new versions, and whether it starts with the system.

use axum::Router;
use axum::extract::State;
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};

use super::{App, DONE, Done, Json, Reply, reply};
use crate::install::autostart;
use crate::update::UpdateView;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/update", get(update))
        .route("/update/check", post(check))
        .route("/update/seen", post(seen))
        .route("/update/install", post(install).delete(cancel))
        .route("/unfinished", get(unfinished))
        .route("/autostart", get(starts).put(change_start))
}

async fn update(State(app): State<App>) -> Reply<UpdateView> {
    reply(app.updater.view())
}

async fn check(State(app): State<App>) -> Reply<UpdateView> {
    reply(app.updater.check().await?)
}

/// The user was told of the new version, or of how the last one went.
async fn seen(State(app): State<App>) -> Done {
    app.workspace.update_was_seen();
    DONE
}

async fn install(State(app): State<App>) -> Reply<UpdateView> {
    app.updater.begin(false)?;
    reply(app.updater.view())
}

async fn cancel(State(app): State<App>) -> Done {
    app.updater.cancel();
    DONE
}

#[derive(Serialize)]
struct Unfinished {
    reasons: Vec<&'static str>,
}

/// For whoever is about to end the service.
async fn unfinished(State(app): State<App>) -> Reply<Unfinished> {
    reply(Unfinished {
        reasons: app.updater.unfinished(),
    })
}

#[derive(Serialize)]
struct Start {
    /// Only an installed program can be started by the system.
    available: bool,
    on: bool,
}

async fn starts() -> Reply<Start> {
    let available = autostart::is_available();
    reply(Start {
        available,
        // Otherwise it is about another copy of the program.
        on: available && autostart::is_on().await?,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartChange {
    on: bool,
}

async fn change_start(Json(change): Json<StartChange>) -> Reply<Start> {
    autostart::set(change.on).await?;
    starts().await
}
