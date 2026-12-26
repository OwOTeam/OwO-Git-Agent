//! Tools of MCP servers the user has added.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::asking::{ask, chat_server, fixture, results};
use common::server::{FakeServer, stream_of};
use owo_git_domain::chat::{Consent, Question};
use owo_git_domain::model::AiPolicy;
use owo_git_domain::task::Outcome;
use owo_git_engine::workspace::{ProviderChange, Reach, ServerChange};
use serde_json::json;

fn stand_in(kind: &str) -> String {
    let program = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/agents/mcp");
    format!("python3 '{program}' {kind}")
}

fn server_change(reach: Reach) -> ServerChange {
    ServerChange {
        name: "My weather".to_owned(),
        reach,
        on: true,
        allowed: Vec::new(),
        secret: Some("SECRET_WORD=please".to_owned()),
        fields: Default::default(),
        projects: None,
    }
}

#[tokio::test]
async fn servers_of_both_generations_are_asked_about_once() {
    for kind in ["old", "new"] {
        let calls = [("mcp_My_weather_weather_now", json!({ "city": "Berlin" }))];
        let server = chat_server(&calls).await;
        let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
        let line = stand_in(kind);
        let added = fixture
            .workspace
            .add_tool_server(server_change(Reach::Program { line }));
        let added = added.await.unwrap();
        assert!(added.has_secret);
        let views = serde_json::to_string(&fixture.workspace.tool_servers().await).unwrap();
        assert!(!views.contains("please"));

        let (answer, questions, _) = ask(&fixture, Consent::Always).await;
        let answer = answer.unwrap();
        assert_eq!(
            answer.used[0].server.as_deref(),
            Some("My weather"),
            "{kind}"
        );
        assert_eq!(answer.used[0].tool, "weather.now");
        let [Question::Tool { about, .. }] = &questions[..] else {
            panic!("{kind}: {questions:?}");
        };
        assert!(about.contains("Berlin"));
        assert_eq!(results(&server), ["Berlin: sunny please\n[image]"]);
        let tools = fixture.workspace.test_tool_server(&added.server.id).await;
        let names: Vec<String> = tools.unwrap().into_iter().map(|tool| tool.name).collect();
        assert_eq!(names, ["weather.now", "second"]);

        // From now on nobody is asked, until the user takes it back.
        let server = chat_server(&calls).await;
        let change = ProviderChange {
            name: None,
            base_url: server.url.clone(),
            model: "test-model".to_owned(),
            key: None,
        };
        fixture
            .workspace
            .save_provider("ollama", change)
            .await
            .unwrap();
        let (_, questions, _) = ask(&fixture, Consent::No).await;
        assert!(questions.is_empty());
        let now = fixture.workspace.tool_servers().await.remove(0).server;
        assert_eq!(now.allowed, ["weather.now"]);
    }
}

#[tokio::test]
async fn a_server_that_is_gone_does_not_stop_the_answer() {
    let server = chat_server(&[("mcp_My_weather_weather_now", json!({ "city": "gone" }))]).await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
    let line = stand_in("new");
    let change = server_change(Reach::Program { line });
    fixture.workspace.add_tool_server(change).await.unwrap();
    let line = "no-such-program-anywhere".to_owned();
    let change = ServerChange {
        name: "Missing".to_owned(),
        ..server_change(Reach::Program { line })
    };
    fixture.workspace.add_tool_server(change).await.unwrap();
    let (answer, _, _) = ask(&fixture, Consent::Once).await;
    let used = answer.unwrap().used;
    let shown: Vec<_> = used
        .iter()
        .map(|used| (used.about.as_str(), used.outcome))
        .collect();
    assert_eq!(shown[0], ("mcp_program_missing", Outcome::Failed));
    assert_eq!(shown[1].1, Outcome::Failed);
}

#[tokio::test]
async fn an_address_gets_the_token_and_the_headers_of_the_standard() {
    let list = json!({ "jsonrpc": "2.0", "id": 2, "result": { "tools": [{ "name": "sql",
        "inputSchema": { "type": "object", "properties": {
            "region": { "type": "string", "x-mcp-header": "Region" } } } }] } });
    let hello =
        json!({ "jsonrpc": "2.0", "id": 1, "result": { "supportedVersions": ["2026-07-28"] } });
    let progress = json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": {} });
    let done = json!({ "jsonrpc": "2.0", "id": 3, "result": { "content": [{ "type": "text", "text": "ok" }] } });
    let json_kind = "application/json";
    let far = FakeServer::in_turn(vec![
        (200, json_kind, hello.to_string()),
        (200, json_kind, list.to_string()),
        (200, "text/event-stream", stream_of(&[progress, done])),
    ])
    .await;
    let server = chat_server(&[("mcp_My_weather_sql", json!({ "region": "Köln" }))]).await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
    let mut change = server_change(Reach::Address {
        url: far.url.clone(),
    });
    change.secret = Some("top-secret".to_owned());
    fixture.workspace.add_tool_server(change).await.unwrap();
    ask(&fixture, Consent::Once).await.0.unwrap();
    assert_eq!(results(&server), ["ok"]);
    let (head, body) = far.last_request();
    for line in [
        "authorization: bearer top-secret",
        "mcp-protocol-version: 2026-07-28",
        "mcp-method: tools/call",
        "mcp-name: sql",
        "mcp-param-region: =?base64?s8o2bg4=?=",
    ] {
        assert!(head.contains(line), "{line} is missing in {head}");
    }
    assert_eq!(body["params"]["arguments"]["region"], "Köln");
}

#[tokio::test]
async fn a_private_project_is_not_described_to_a_server_elsewhere() {
    let server = chat_server(&[]).await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
    let mut entry = fixture.workspace.repo(&fixture.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    fixture.workspace.update(entry).unwrap();
    let url = "https://mcp.invalid/mcp".to_owned();
    let change = server_change(Reach::Address { url });
    fixture.workspace.add_tool_server(change).await.unwrap();
    // Not even an attempt to reach it.
    assert!(ask(&fixture, Consent::No).await.0.unwrap().used.is_empty());
}
