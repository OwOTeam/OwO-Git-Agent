//! What an operation will do, and whether it is still the same later.

use axum::Router;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::routing::post;
use owo_git_engine::workspace::{Forecast, Plan};

use super::{ApiError, App, Json, Reply, reply};

const HEADER: &str = "x-rehearsed";

/// The state in which the user agreed, from the header `X-Rehearsed`. An
/// operation is refused if there is another one by now. Without the header,
/// nothing is compared.
pub struct Seen(Option<String>);

impl Seen {
    pub fn state(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl<S: Sync> FromRequestParts<S> for Seen {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        let value = parts.headers.get(HEADER);
        // Something that cannot be read is not the state that was shown.
        Ok(Seen(value.map(|value| {
            String::from_utf8_lossy(value.as_bytes()).into_owned()
        })))
    }
}

pub fn routes() -> Router<App> {
    Router::new().route("/projects/{id}/forecast", post(forecast))
}

async fn forecast(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(plan): Json<Plan>,
) -> Reply<Forecast> {
    reply(app.workspace.forecast(&id, &plan).await?)
}
