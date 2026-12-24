//! Runs a repeated request only once.
//!
//! When a connection breaks, the caller cannot know whether a commit happened.
//! It sends the same request again with the same `Idempotency-Key` and gets
//! the first answer instead of a second commit.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request, State};
use axum::http::Method;
use axum::http::response::Parts;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use owo_git_domain::diff::fingerprint;
use owo_git_engine::{EngineError, Result};
use tokio::sync::OnceCell;

use crate::api::{ApiError, App, MAX_BODY};

const HEADER: &str = "idempotency-key";
const LIFETIME: Duration = Duration::from_secs(600);
/// More keys than this at once are not remembered, but still work.
const MAX_KEYS: usize = 1000;

type Answer = Arc<OnceCell<(Parts, Bytes)>>;

struct Known {
    since: Instant,
    /// What was asked, so that a key cannot be used for something else.
    request: String,
    answer: Answer,
}

#[derive(Default)]
pub struct Replays(Mutex<HashMap<String, Known>>);

impl Replays {
    fn enter(&self, key: &str, request: String) -> Result<Answer> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.retain(|_, entry| entry.since.elapsed() < LIFETIME);
        if let Some(entry) = known.get(key) {
            if entry.request != request {
                return Err(EngineError::new("key_reused", key));
            }
            return Ok(Arc::clone(&entry.answer));
        }
        let answer = Answer::default();
        if known.len() < MAX_KEYS {
            let entry = Known {
                since: Instant::now(),
                request,
                answer: Arc::clone(&answer),
            };
            known.insert(key.to_owned(), entry);
        }
        Ok(answer)
    }

    fn forget(&self, key: &str) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.remove(key);
    }
}

/// Applies to POST only: the other methods can be repeated anyway. Answers of
/// models are streamed and change nothing, so they are left out.
pub async fn replay(State(app): State<App>, request: Request, next: Next) -> Response {
    let key = request
        .headers()
        .get(HEADER)
        .and_then(|key| key.to_str().ok());
    let applies = request.method() == Method::POST && !request.uri().path().contains("/assist/");
    let Some(key) = key.filter(|key| applies && (8..=64).contains(&key.len())) else {
        return next.run(request).await;
    };
    let key = key.to_owned();
    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, MAX_BODY).await else {
        return ApiError(EngineError::code("bad_request")).into_response();
    };
    let what = format!("{} {}", parts.uri, fingerprint(&body));
    let answer = match app.replays.enter(&key, what) {
        Ok(answer) => answer,
        Err(error) => return ApiError(error).into_response(),
    };
    if answer.initialized() {
        tracing::info!("repeated request, first answer sent again");
    }
    let (parts, body) = answer
        .get_or_init(async || {
            let request = Request::from_parts(parts, Body::from(body));
            let (parts, body) = next.run(request).await.into_parts();
            let body = to_bytes(body, usize::MAX).await.unwrap_or_default();
            (parts, body)
        })
        .await
        .clone();
    // A failure of this program may be gone the next time.
    if parts.status.is_server_error() {
        app.replays.forget(&key);
    }
    Response::from_parts(parts, Body::from(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_belongs_to_one_request() {
        let replays = Replays::default();
        let first = replays.enter("key-1", "a".to_owned()).unwrap();
        let again = replays.enter("key-1", "a".to_owned()).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        let error = replays.enter("key-1", "b".to_owned()).unwrap_err();
        assert_eq!(error.code, "key_reused");
        replays.forget("key-1");
        assert!(replays.enter("key-1", "b".to_owned()).is_ok());
    }
}
