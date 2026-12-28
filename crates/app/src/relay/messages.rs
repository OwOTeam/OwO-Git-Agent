//! Exercise the private Messages routes with an invented provider.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::{access::Access, api};
use axum::http::{HeaderMap, Uri};
use owo_git_domain::{
    model::{AgentPolicy, AiPolicy},
    usage::{Feature, Tokens},
};
use owo_git_engine::{
    ledger::{Ledger, now},
    store::{Home, new_entry},
    workspace::{ProviderChange, ToolAbility, Workspace},
};
use std::sync::Arc;
use tokio::net::TcpListener;

const MODEL: &str = "claude-sonnet-5";
const PROMPT: &str = r#"{ "model" : "claude-sonnet-5", "messages":[{"role":"assistant","content":[{"type":"thinking","thinking":"a\/b","signature":"\u0061\u0062"}]}], "stream":true }"#;
const STREAM: &str = concat!(
    "event: message_start\r\ndata: {\"type\":\"message_start\",\"message\":{\"model\":\"claude-resolved\",\"usage\":{\"input_tokens\":3,\"cache_read_input_tokens\":7,\"cache_creation_input_tokens\":2,\"output_tokens\":1}}}\r\n\r\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\", \"delta\":{\"type\":\"signature_delta\",\"signature\":\"a\\/b\"}}\n\n",
    "event: message_delta\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":4}}\n\n",
    "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n"
);

type Seen = (String, HeaderMap, String);

async fn fake(
    State(send): State<mpsc::Sender<Seen>>,
    uri: Uri,
    headers: HeaderMap,
    body: String,
) -> Response {
    if uri.path() == "/api/tags" {
        return StatusCode::NOT_FOUND.into_response();
    }
    if uri.path() == "/api/show" {
        return Json(json!({"model_info":{"test.context_length":8192}})).into_response();
    }
    send.send((uri.path().to_owned(), headers, body.clone()))
        .await
        .unwrap();
    if uri.path().ends_with("/count_tokens") {
        return Json(json!({"input_tokens":11})).into_response();
    }
    let request: Value = serde_json::from_str(&body).unwrap();
    if request["tools"][0]["name"] == "echo" {
        let messages = &request["messages"];
        if let Some(word) = messages[2]["content"][0]["content"].as_str() {
            return Json(json!({"stop_reason":"end_turn","content":[{"type":"text","text":word}]}))
                .into_response();
        }
        let word = messages[0]["content"]
            .as_str()
            .unwrap()
            .split_once("with word ")
            .unwrap()
            .1
            .split_once('.')
            .unwrap()
            .0;
        let arg = json!({"word":word}).to_string();
        let events = [
            json!({"type":"message_start","message":{"usage":{"input_tokens":3}}}),
            json!({"type":"content_block_start","content_block":{"type":"tool_use","id":"one","name":"echo","input":{}}}),
            json!({"type":"content_block_delta","delta":{"type":"input_json_delta","partial_json":arg}}),
            json!({"type":"content_block_stop"}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":4}}),
            json!({"type":"message_stop"}),
        ];
        let stream: String = events
            .iter()
            .map(|event| format!("data: {event}\n\n"))
            .collect();
        return ([(header::CONTENT_TYPE, "text/event-stream")], stream).into_response();
    }
    if request["ordinary"] == true {
        return Json(
            json!({"model":"claude-ordinary","usage":{"input_tokens":3,"output_tokens":4}}),
        )
        .into_response();
    }
    if let Some(status) = request["status"].as_u64() {
        return StatusCode::from_u16(status as u16).unwrap().into_response();
    }
    if request["error"] == true || request["partial"] == true {
        let first = STREAM.split("event: message_delta").next().unwrap();
        let end = if request["error"] == true {
            r#"{"type":"error","error":{"message":"private"}}"#
        } else {
            r#"{"type":"message_stop"}"#
        };
        return (
            [(header::CONTENT_TYPE, "text/event-stream")],
            format!("{first}data: {end}\n\n"),
        )
            .into_response();
    }
    if request["oversize"] == true {
        // Stream repeated chunks so the provider allocates only one MiB.
        let chunk = axum::body::Bytes::from(vec![b'x'; 1024 * 1024]);
        let first = tokio_stream::once(Ok::<_, Infallible>(axum::body::Bytes::from_static(
            b"data: {\"type\":\"message_start\"}\n\n",
        )));
        let body = first.chain(tokio_stream::iter((0..64).map(move |_| Ok(chunk.clone()))));
        return (
            [(header::CONTENT_TYPE, "text/event-stream")],
            Body::from_stream(body),
        )
            .into_response();
    }
    if request["cut"] == true {
        return (
            [(header::CONTENT_TYPE, "text/event-stream")],
            "data: {\"type\":\"message_start\"}\n\n",
        )
            .into_response();
    }
    ([(header::CONTENT_TYPE, "text/event-stream")], STREAM).into_response()
}

#[tokio::test]
async fn messages_are_bound_private_counted_once_and_end_with_the_turn() {
    let secret = format!("{}-{}", "provider", "only");
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let access = Arc::new(Access::load(&home).unwrap());
    let ws = Arc::new(Workspace::open(home).unwrap());
    let mut repo = new_entry(folder.path());
    repo.ai_policy = AiPolicy::Allow;
    repo.agent_policy = AgentPolicy::Allow;
    let id = ws.restore(repo).unwrap().id;
    let (send, mut received) = mpsc::channel(16);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let provider = Router::new().fallback(fake).with_state(send);
    let upstream = tokio::spawn(async move { axum::serve(listener, provider).await.unwrap() });
    ws.save_provider(
        "anthropic",
        ProviderChange {
            name: None,
            base_url: url,
            model: MODEL.to_owned(),
            key: Some(secret.clone()),
        },
    )
    .await
    .unwrap();
    let trial = ws.tries_tools("anthropic", MODEL).await.unwrap();
    assert_eq!(trial.result, ToolAbility::Yes);
    assert_eq!(trial.warnings, ["small_context"]);
    for i in [0, 1] {
        let (path, headers, body) = received.recv().await.unwrap();
        assert_eq!(path, "/v1/messages");
        assert!(headers["x-api-key"] == secret.as_str());
        assert!(!body.contains(&id));
        let request: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(request["max_tokens"], 128);
        if i == 1 {
            assert_eq!(request["messages"][2]["content"][0]["tool_use_id"], "one");
        }
    }
    let ticket = ws
        .relay_ticket(&id, "task", "anthropic", MODEL)
        .await
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = api::router(App::new(ws.clone(), access, addr.port()));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let url = format!("http://{addr}/relay/{}/v1", ticket.id());
    let post = |path: &str| {
        client
            .post(format!("{url}/{path}"))
            .bearer_auth(ticket.word())
            .header("x-api-key", format!("{}-{}", "untrusted", "client"))
            .header("x-other", "private")
            .header("anthropic-version", "2023-06-01")
            .header("anthropic-beta", "alpha,beta")
    };
    let body = PROMPT.replace(MODEL, "claude-haiku-4-5");
    let count = post("messages/count_tokens")
        .body(body)
        .send()
        .await
        .unwrap();
    assert_eq!(count.json::<Value>().await.unwrap()["input_tokens"], 11);
    for (path, model) in [
        ("responses", MODEL),
        ("messages", "claude-opus-5"),
        ("messages", "other"),
    ] {
        let response = post(path)
            .json(&json!({"model":model}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 400);
    }
    let answer = post("messages").body(PROMPT).send().await.unwrap();
    assert_eq!(answer.text().await.unwrap(), STREAM);
    for expected in ["/v1/messages/count_tokens", "/v1/messages"] {
        let (path, headers, body) = received.recv().await.unwrap();
        assert_eq!(path, expected);
        assert!(headers["x-api-key"] == secret.as_str());
        assert_eq!(headers["anthropic-version"], "2023-06-01");
        assert_eq!(headers["anthropic-beta"], "alpha,beta");
        assert!(!headers.contains_key("authorization") && !headers.contains_key("x-other"));
        assert!(!body.contains(ticket.word()));
        assert_eq!(body, PROMPT);
    }
    let bills = Ledger::open(ws.home())
        .unwrap()
        .records(0, now() + 1)
        .unwrap();
    assert_eq!(bills.len(), 3);
    assert!(
        bills[..2]
            .iter()
            .all(|b| b.feature == Feature::Test && b.project.is_empty())
    );
    assert_eq!(bills[2].feature, Feature::Task);
    assert_eq!(bills[2].model, "claude-resolved");
    post("messages")
        .json(&json!({"model":MODEL,"ordinary":true}))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let ledger = Ledger::open(ws.home()).unwrap();
    assert_eq!(
        ledger.records(0, now() + 1).unwrap().last().unwrap().model,
        "claude-ordinary"
    );
    // Make room for the rest of the fake provider's observations.
    while received.try_recv().is_ok() {}
    assert_eq!(
        bills[2].tokens,
        Some(Tokens {
            input: 3,
            cached: 7,
            cache_write: 2,
            output: 4
        })
    );
    for status in [429, 503] {
        {
            let response = post("messages")
                .json(&json!({"model":MODEL,"status":status}))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status().as_u16(), status);
            assert!(ws.relay_access(ticket.id(), ticket.word()).is_ok());
        }
        let response = post("messages")
            .json(&json!({"model":MODEL,"partial":true}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let _ = response.bytes().await.unwrap();
        let bills = Ledger::open(ws.home())
            .unwrap()
            .records(0, now() + 1)
            .unwrap();
        let latest = bills.last().unwrap();
        assert!(latest.reached && latest.tokens.is_none() && latest.cost.is_none());
        let rejected = &bills[bills.len() - 2];
        assert!(!rejected.reached && rejected.cost == Some(0));
    }
    for case in ["status", "error", "oversize"] {
        let once = ws
            .relay_ticket(&id, "more", "anthropic", MODEL)
            .await
            .unwrap();
        let send = || {
            client
                .post(format!("http://{addr}/relay/{}/v1/messages", once.id()))
                .bearer_auth(once.word())
                .json(&json!({"model":MODEL,case:if case=="status"{json!(429)}else{json!(true)}}))
                .send()
        };
        if case == "status" {
            assert_eq!(send().await.unwrap().status(), 429);
            let url = format!("http://{addr}/relay/{}/v1/messages", once.id());
            let other = client
                .post(&url)
                .bearer_auth(once.word())
                .json(&json!({"model":MODEL,"status":503}))
                .send()
                .await
                .unwrap();
            assert_eq!(other.status(), 503);
            assert!(ws.relay_access(once.id(), once.word()).is_ok());
            client
                .post(format!("{url}/count_tokens"))
                .bearer_auth(once.word())
                .body(PROMPT)
                .send()
                .await
                .unwrap();
            assert!(ws.relay_access(once.id(), once.word()).is_ok());
        }
        let reply = send().await.unwrap().text().await.unwrap();
        assert!(!reply.contains("private"));
        if case != "status" {
            assert!(reply.contains("event: error"));
        }
        assert!(ws.relay_access(once.id(), once.word()).is_err());
    }
    let cut = post("messages")
        .json(&json!({"model":MODEL,"cut":true}))
        .send()
        .await
        .unwrap();
    let _ = cut.bytes().await;
    assert!(ws.relay_access(ticket.id(), ticket.word()).is_err());
    upstream.abort();
    server.abort();
}
