//! The GitHub account.

use axum::Router;
use axum::extract::State;
use axum::routing::{get, post, put};
use owo_git_engine::github::{AccountKey, LoginCode};
use owo_git_engine::workspace::{GitHubState, Thanks};
use serde::{Deserialize, Serialize};

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/github", get(read).delete(logout))
        .route("/github/login", post(login).delete(cancel_login))
        .route("/github/token", put(save_token).delete(forget_token))
        .route("/github/keys", post(send_key))
        .route("/github/star", get(star).put(give_star).delete(take_star))
}

async fn read(State(app): State<App>) -> Reply<GitHubState> {
    reply(app.workspace.github_state().await?)
}

/// Of `gh`. A token that was entered here has its own way.
async fn logout(State(app): State<App>) -> Done {
    app.workspace.github_logout().await?;
    DONE
}

async fn login(State(app): State<App>) -> Reply<LoginCode> {
    reply(app.workspace.github_login().await?)
}

async fn cancel_login(State(app): State<App>) -> Done {
    app.workspace.cancel_github_login();
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Token {
    token: String,
}

async fn save_token(State(app): State<App>, Json(body): Json<Token>) -> Done {
    app.workspace.save_github_token(&body.token).await?;
    DONE
}

async fn forget_token(State(app): State<App>) -> Done {
    app.workspace.forget_github_token().await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    fingerprint: String,
}

async fn send_key(State(app): State<App>, Json(body): Json<Key>) -> Reply<Vec<AccountKey>> {
    reply(app.workspace.send_key_to_github(&body.fingerprint).await?)
}

#[derive(Serialize)]
struct Star {
    /// `None` without a sign-in.
    starred: Option<bool>,
}

/// About this program itself. There is no way to name another repository.
async fn star(State(app): State<App>) -> Reply<Star> {
    let starred = app.workspace.star().await?;
    reply(Star { starred })
}

async fn give_star(State(app): State<App>) -> Reply<Thanks> {
    reply(app.workspace.give_star().await?)
}

async fn take_star(State(app): State<App>) -> Done {
    app.workspace.take_star().await?;
    DONE
}
