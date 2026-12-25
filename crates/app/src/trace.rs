//! Gives every request an id, records how it went, and writes errors in the
//! one shape all of them have.

use std::time::Instant;

use axum::extract::Request;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use owo_git_domain::codes::{self, Area};
use owo_git_engine::EngineError;
use serde_json::{Value, json};
use tracing::Instrument;

const HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// Where agents outside say each of their steps.
const STEPS: &str = "/api/v1/agents/steps";

/// Found in the log lines, the answer header and the body of an error.
#[derive(Debug, Clone)]
pub struct TraceId(pub String);

pub async fn trace(mut request: Request, next: Next) -> Response {
    let id = given_id(request.headers()).unwrap_or_else(new_id);
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    request.extensions_mut().insert(TraceId(id.clone()));

    let span = tracing::info_span!("request", trace_id = %id);
    let started = Instant::now();
    let mut response = next.run(request).instrument(span.clone()).await;

    let milliseconds = started.elapsed().as_millis() as u64;
    let status = response.status().as_u16();
    let failure = response.extensions_mut().remove::<EngineError>();
    span.in_scope(|| match &failure {
        Some(error) if codes::find(error.code).area() == Area::Program => {
            tracing::error!(%method, path, status, milliseconds, code = error.code, detail = error.detail, "failed");
        }
        Some(error) => {
            tracing::info!(%method, path, status, milliseconds, code = error.code, "refused");
        }
        // Both happen every few seconds and would bury the rest.
        None if method == Method::GET || path == STEPS => tracing::debug!(%method, path, status, milliseconds, "done"),
        None => tracing::info!(%method, path, status, milliseconds, "done"),
    });
    if let Some(error) = failure {
        response = (response.status(), axum::Json(envelope(&error, &id))).into_response();
    }
    if let Ok(value) = HeaderValue::from_str(&id) {
        response.headers_mut().insert(HEADER, value);
    }
    response
}

/// The body of every error.
pub fn envelope(error: &EngineError, trace_id: &str) -> Value {
    let code = codes::find(error.code);
    let details: Vec<Value> = if error.detail.is_empty() {
        Vec::new()
    } else {
        vec![json!({ "text": error.detail })]
    };
    json!({
        "code": code.full(),
        "message": code.message,
        "trace_id": trace_id,
        "details": details,
    })
}

pub fn status_of(error: &EngineError) -> StatusCode {
    let code = codes::find(error.code);
    match code.area() {
        Area::Program => StatusCode::INTERNAL_SERVER_ERROR,
        Area::Access if code.name == "signed_out" => StatusCode::UNAUTHORIZED,
        Area::Access => StatusCode::FORBIDDEN,
        // Numbers from 20400 on are things that were not found.
        Area::Request if code.number >= 20_400 => StatusCode::NOT_FOUND,
        Area::Request => StatusCode::BAD_REQUEST,
        Area::Project => StatusCode::CONFLICT,
        Area::Service => StatusCode::BAD_GATEWAY,
    }
}

/// Takes over the id of the caller if it is harmless in a log file.
fn given_id(headers: &HeaderMap) -> Option<String> {
    let id = headers.get(HEADER)?.to_str().ok()?;
    let harmless = (8..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    harmless.then(|| id.to_owned())
}

fn new_id() -> String {
    let mut bytes = [0; 8];
    // Without random numbers the id is not unique, which only hurts searching.
    let _ = getrandom::fill(&mut bytes);
    format!("{:016x}", u64::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_have_one_shape() {
        let error = EngineError::new("git_dirty", "text of git");
        let body = envelope(&error, "abc");
        assert_eq!(body["code"], "30103_git_dirty");
        assert_eq!(body["details"][0]["text"], "text of git");
        assert_eq!(body["trace_id"], "abc");
        assert_eq!(
            envelope(&EngineError::code("git_dirty"), "abc")["details"],
            json!([])
        );
    }

    #[test]
    fn the_status_follows_from_the_area() {
        let status = |code| status_of(&EngineError::code(code)).as_u16();
        assert_eq!(status("io_failed"), 500);
        assert_eq!(status("signed_out"), 401);
        assert_eq!(status("foreign_address"), 403);
        assert_eq!(status("bad_request"), 400);
        assert_eq!(status("unknown_project"), 404);
        assert_eq!(status("git_dirty"), 409);
        assert_eq!(status("ai_timeout"), 502);
    }

    #[test]
    fn only_harmless_ids_are_taken_over() {
        let check = |id: &'static str| {
            let headers = HeaderMap::from_iter([(HEADER, HeaderValue::from_static(id))]);
            given_id(&headers)
        };
        assert_eq!(check("abcd-1234").as_deref(), Some("abcd-1234"));
        assert_eq!(check("short"), None);
        assert_eq!(check("abcd 1234 \"x\""), None);
    }
}
