//! Single cards of the board. Rules: `docs/DESIGN.md`, sections 5.9 and 5.55.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{post, put};
use owo_git_domain::board::Stage;
use owo_git_domain::board::order::Beside;
use owo_git_engine::workspace::{BoardView, ClaimWish, LabelChange};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board/cards", post(add))
        .route(
            "/projects/{id}/board/cards/{card}",
            put(change).delete(remove),
        )
        .route("/projects/{id}/board/cards/{card}/restore", post(restore))
        .route("/projects/{id}/board/cards/{card}/tick", put(tick))
        .route("/projects/{id}/board/cards/{card}/labels", put(label))
        .route(
            "/projects/{id}/board/cards/{card}/labels/preview",
            post(preview),
        )
        .route("/projects/{id}/board/cards/{card}/weight", put(weigh))
        .route("/projects/{id}/board/cards/{card}/place", put(place))
        .route("/projects/{id}/board/cards/{card}/claim", put(claim))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    title: String,
    note: String,
    stage: Stage,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    title: String,
    note: String,
    stage: Stage,
    /// Back above the columns, whatever the stage.
    #[serde(default)]
    unsorted: bool,
}

async fn add(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Words>,
) -> Reply<BoardView> {
    reply(
        app.workspace
            .add_card(&id, &body.title, &body.note, body.stage)?,
    )
}

async fn change(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Change>,
) -> Reply<BoardView> {
    let workspace = &app.workspace;
    reply(workspace.change_card(
        &id,
        &card,
        &body.title,
        &body.note,
        body.stage,
        body.unsorted,
    )?)
}

async fn remove(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
) -> Reply<BoardView> {
    reply(app.workspace.remove_card(&id, &card)?)
}

async fn restore(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
) -> Reply<BoardView> {
    reply(app.workspace.restore_card(&id, &card)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tick {
    ticked: bool,
}

/// Changes one box in a file of the project.
async fn tick(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Tick>,
) -> Reply<BoardView> {
    reply(app.workspace.tick_card(&id, &card, body.ticked).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Labels {
    labels: Vec<String>,
}

/// What would change in the file of a card.
async fn preview(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Labels>,
) -> Reply<LabelChange> {
    let change = app.workspace.labels_in_file(&id, &card, &body.labels);
    reply(change.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    labels: Vec<String>,
    /// The line in the file as the user has seen it. With it, the labels are
    /// written there. Without it, only the board knows them.
    line: Option<String>,
}

async fn label(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Label>,
) -> Reply<BoardView> {
    let workspace = &app.workspace;
    reply(match body.line {
        Some(line) => {
            let written = workspace.write_labels(&id, &card, &body.labels, &line);
            written.await?
        }
        None => workspace.label_card(&id, &card, &body.labels)?,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Weigh {
    /// From 0 to 3. `null` follows the marks again.
    weight: Option<u8>,
}

async fn weigh(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Weigh>,
) -> Reply<BoardView> {
    reply(app.workspace.weigh_card(&id, &card, body.weight)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    stage: Stage,
    /// Above the columns, whatever the stage.
    #[serde(default)]
    unsorted: bool,
    /// The card below it.
    before: Option<String>,
    /// The card above it, if there is none below.
    after: Option<String>,
}

async fn place(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Place>,
) -> Reply<BoardView> {
    let before = body.before.as_deref().map(Beside::Before);
    let beside = before.or(body.after.as_deref().map(Beside::After));
    let column = (body.stage, body.unsorted);
    reply(app.workspace.place_card(&id, &card, column, beside)?)
}

async fn claim(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(wish): Json<ClaimWish>,
) -> Reply<BoardView> {
    reply(app.workspace.claim_card(&id, &card, &wish)?)
}
