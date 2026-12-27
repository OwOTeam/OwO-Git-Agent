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
/// More than this at once push out the oldest answers.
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
        if known.len() >= MAX_KEYS {
            // Those still running are the ones that must not run twice.
            let answered = known.iter().filter(|(_, entry)| entry.answer.initialized());
            let oldest = answered.min_by_key(|(_, entry)| entry.since);
            if let Some(key) = oldest.map(|(key, _)| key.clone()) {
                known.remove(&key);
            }
        }
        let answer = Answer::default();
        let entry = Known {
            since: Instant::now(),
            request,
            answer: Arc::clone(&answer),
        };
        known.insert(key.to_owned(), entry);
        Ok(answer)
    }

    fn forget(&self, key: &str) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.remove(key);
    }
}

/// Applies to POST only: the other methods can be repeated anyway. Answers of
/// models are streamed and change nothing, and every key pressed in a terminal
/// is a request of its own, so both are left out.
pub async fn replay(State(app): State<App>, request: Request, next: Next) -> Response {
    let key = request
        .headers()
        .get(HEADER)
        .and_then(|key| key.to_str().ok());
    let path = request.uri().path();
    let left_out = path.contains("/assist/")
        || path.contains("/terminals/")
        || path.ends_with("/feedback/preview");
    let feedback = path.ends_with("/feedback");
    let applies = request.method() == Method::POST && !left_out;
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
    // A feedback request may have made a public issue even after an error.
    if parts.status.is_server_error() && !feedback {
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

    #[test]
    fn the_newest_keys_are_always_known() {
        let replays = Replays::default();
        let running = replays.enter("running", "a".to_owned()).unwrap();
        for number in 0..MAX_KEYS + 5 {
            let answer = replays.enter(&format!("key-{number}"), "a".to_owned());
            let empty = Response::new(()).into_parts().0;
            answer.unwrap().set((empty, Bytes::new())).unwrap();
        }
        let known = replays.0.lock().unwrap();
        assert_eq!(known.len(), MAX_KEYS);
        assert!(Arc::ptr_eq(&known["running"].answer, &running));
        assert!(known.contains_key(&format!("key-{}", MAX_KEYS + 4)));
        assert!(!known.contains_key("key-0"));
    }
}
