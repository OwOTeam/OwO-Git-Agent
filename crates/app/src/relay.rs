//! The local model endpoint is deliberately outside the UI API. In particular
//! no replay, tracing of paths or detached write handler applies here.

use crate::api::App;
use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{Path, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use owo_git_domain::codes;
use owo_git_engine::EngineError;
use serde_json::{Value, json};
use std::convert::Infallible;
use tokio::sync::{Semaphore, mpsc};
use tokio_stream::{StreamExt, wrappers::ReceiverStream};
use tokio_util::sync::CancellationToken;

const MAX_BODY: usize = 64 * 1024 * 1024;
static STREAMS: Semaphore = Semaphore::const_new(4);

pub fn routes() -> Router<App> {
    Router::new()
        .route("/{id}/v1/responses", post(responses).fallback(missing))
        .route("/{id}/v1/messages", post(messages).fallback(missing))
        .route(
            "/{id}/v1/messages/count_tokens",
            post(count_tokens).fallback(missing),
        )
        .fallback(missing)
}

async fn missing() -> StatusCode {
    StatusCode::NOT_FOUND
}

fn refused(error: EngineError) -> Response {
    let status = match error.code {
        "signed_out" => StatusCode::UNAUTHORIZED,
        "ai_local_only" | "ai_consent_needed" | "agent_consent_needed" => StatusCode::FORBIDDEN,
        "ai_rate_limited" => StatusCode::TOO_MANY_REQUESTS,
        "ai_unavailable" => StatusCode::SERVICE_UNAVAILABLE,
        "ai_key_rejected" => StatusCode::UNAUTHORIZED,
        "ai_too_long" => StatusCode::PAYLOAD_TOO_LARGE,
        "bad_request" | "relay_protocol" | "relay_call" | "relay_arguments" | "ai_bad_request" => {
            StatusCode::BAD_REQUEST
        }
        _ => StatusCode::BAD_GATEWAY,
    };
    let code = codes::find(error.code);
    let mut message = code.message.to_owned();
    if error.code == "bad_request" {
        message.push(' ');
        message.push_str(&error.detail);
    }
    let mut response = (
        status,
        Json(json!({"error":{"code":code.name,"message":message}})),
    )
        .into_response();
    if status == StatusCode::TOO_MANY_REQUESTS
        && let Ok(seconds) = error.detail.parse::<u32>()
    {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, seconds.into());
    }
    response
}

async fn responses(State(app): State<App>, Path(id): Path<String>, request: Request) -> Response {
    relay(app, id, request, Endpoint::Responses).await
}

async fn messages(State(app): State<App>, Path(id): Path<String>, request: Request) -> Response {
    relay(app, id, request, Endpoint::Messages).await
}

async fn count_tokens(
    State(app): State<App>,
    Path(id): Path<String>,
    request: Request,
) -> Response {
    relay(app, id, request, Endpoint::Count).await
}

enum Endpoint {
    Responses,
    Messages,
    Count,
}

// A dropped HTTP future may not have reached the engine yet.
struct Reading<'a> {
    app: &'a App,
    id: &'a str,
    word: &'a str,
    done: bool,
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        if !self.done {
            self.app.workspace.disconnect_relay(self.id, self.word);
        }
    }
}

async fn relay(app: App, id: String, request: Request, endpoint: Endpoint) -> Response {
    let Some(word) = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_owned)
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(cancel) = app.workspace.relay_access(&id, &word) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(slot) = STREAMS.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let mut reading = Reading {
        app: &app,
        id: &id,
        word: &word,
        done: false,
    };
    let (parts, body) = request.into_parts();
    let bytes = tokio::select! {
        ()=cancel.cancelled()=>return StatusCode::UNAUTHORIZED.into_response(),
        result=to_bytes(body,MAX_BODY)=>result,
    };
    reading.done = bytes.is_ok();
    drop(reading);
    let Ok(bytes) = bytes else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    if !matches!(endpoint, Endpoint::Responses) {
        let count = matches!(endpoint, Endpoint::Count);
        let (send, receive) = mpsc::channel(8);
        app.answers.spawn(async move {
            let result = app
                .workspace
                .relay_messages(&id, &word, count, parts.headers, bytes.to_vec(), &send)
                .await;
            if let Err(error) = result {
                let _ = send.send(Err(error)).await;
            }
        });
        return forward(ReceiverStream::new(receive), slot, cancel, true).await;
    }
    let Ok(body) = serde_json::from_slice(&bytes) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    drop(bytes);
    let (send, receive) = mpsc::channel(8);
    app.answers.spawn(async move {
        if let Err(error) = app.workspace.relay(&id, &word, body, &send).await {
            let _ = send.send(Err(error)).await;
        }
    });
    let events = ReceiverStream::new(receive).map(|result| {
        result.map(|event: Value| {
            let name = event["type"].as_str().unwrap_or_default();
            (
                true,
                format!("event: {name}\ndata: {event}\n\n").into_bytes(),
            )
        })
    });
    forward(events, slot, cancel, false).await
}

async fn forward(
    mut chunks: impl tokio_stream::Stream<Item = Result<(bool, Vec<u8>), EngineError>>
    + Unpin
    + Send
    + 'static,
    slot: tokio::sync::SemaphorePermit<'static>,
    cancel: CancellationToken,
    messages: bool,
) -> Response {
    let first = match chunks.next().await {
        Some(Ok(chunk)) => chunk,
        Some(Err(error)) => return refused(error),
        None => return StatusCode::BAD_GATEWAY.into_response(),
    };
    let content_type = if first.0 {
        "text/event-stream"
    } else {
        "application/json"
    };
    let mut ended = false;
    let stream = tokio_stream::once(Ok(first))
        .chain(chunks)
        .filter_map(move |part| {
            let _keep = &slot;
            if ended {
                return None;
            }
            if let Ok((_, bytes)) = part {
                // Responses already ends an interrupted stream with response.failed.
                if !cancel.is_cancelled()
                    || (!messages && bytes.starts_with(b"event: response.failed"))
                {
                    return Some(Ok::<_, Infallible>(bytes));
                }
            }
            if !messages {
                return None;
            }
            ended = true;
            let error =
                json!({"type":"error","error":{"type":"api_error","message":"Stream interrupted"}});
            Some(Ok(format!("event: error\ndata: {error}\n\n").into_bytes()))
        });
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

#[cfg(test)]
mod messages;
#[cfg(test)]
mod tests;
