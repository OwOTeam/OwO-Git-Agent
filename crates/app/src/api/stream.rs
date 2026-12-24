//! Sends progress while a model works: one JSON object per line.
//!
//! `{"type":"thinking"}` and `{"type":"text","text":…}` any number of times,
//! then `{"type":"done","result":…}` or `{"type":"error","error":…}`, where the error
//! has the same shape as everywhere else.

use std::convert::Infallible;

use axum::body::{Body, Bytes};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use owo_git_engine::Result;
use owo_git_engine::ai::ProgressSender;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::task::TaskTracker;
use tracing::Instrument;

use crate::trace::{TraceId, envelope};

/// Runs `work` and streams its progress. When the browser closes the
/// connection, `work` is dropped and with it the request to the model.
/// `answers` counts what is running.
pub fn stream<T, F>(
    answers: TaskTracker,
    trace: TraceId,
    work: impl FnOnce(ProgressSender) -> F,
) -> Response
where
    T: Serialize + Send,
    F: Future<Output = Result<T>> + Send + 'static,
{
    let (progress, mut events) = mpsc::channel(32);
    let (lines, output) = mpsc::channel::<Value>(32);
    let work = work(progress);
    let task = async move {
        let mut work = std::pin::pin!(work);
        let result = loop {
            tokio::select! {
                // Progress first, so that no text is lost before the end.
                biased;
                () = lines.closed() => return,
                Some(event) = events.recv() => {
                    if lines.send(json!(event)).await.is_err() {
                        return;
                    }
                }
                result = &mut work => break result,
            }
        };
        while let Ok(event) = events.try_recv() {
            let _ = lines.send(json!(event)).await;
        }
        let last = match result {
            Ok(result) => json!({ "type": "done", "result": result }),
            Err(error) => json!({ "type": "error", "error": envelope(&error, &trace.0) }),
        };
        let _ = lines.send(last).await;
    };
    answers.spawn(task.in_current_span());
    let body = ReceiverStream::new(output)
        .map(|line| Ok::<_, Infallible>(Bytes::from(format!("{line}\n"))));
    let headers = [
        (header::CONTENT_TYPE, "application/x-ndjson"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (headers, Body::from_stream(body)).into_response()
}
