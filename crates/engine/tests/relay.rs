//! Task model relay, never a real agent, login or provider.
#![allow(clippy::unwrap_used)]
#[path = "relay/checks.rs"]
mod checks;
mod common;
#[path = "relay/lifetime.rs"]
mod lifetime;
#[path = "relay/metadata.rs"]
mod metadata;
#[path = "relay/models.rs"]
mod models;
#[path = "relay/tries.rs"]
mod tries;
use metadata::{answer_context, fake_replies, fake_start, fake_stream};

use common::server::{FakeServer, chat_reply, stream_of};
use owo_git_domain::{
    model::{AgentPolicy, AiPolicy},
    usage::Feature,
};
use owo_git_engine::{
    EngineError,
    ledger::{Ledger, now},
    store::{Home, new_entry},
    workspace::{ProviderChange, Ticket, Workspace},
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::mpsc;

const SSE: &str = "text/event-stream";

fn secret() -> String {
    format!("{}-{}", "only", "provider")
}

struct Test {
    _folder: TempDir,
    workspace: Workspace,
    id: String,
}

impl Test {
    async fn new(provider: &str, url: &str, policy: AiPolicy) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
        let mut repo = new_entry(&folder.path().join("local"));
        repo.ai_policy = policy;
        repo.agent_policy = AgentPolicy::Allow;
        let id = workspace.restore(repo).unwrap().id;
        let change = ProviderChange {
            name: None,
            base_url: url.to_owned(),
            model: "default".into(),
            key: Some(secret()),
        };
        workspace.save_provider(provider, change).await.unwrap();
        Self {
            _folder: folder,
            workspace,
            id,
        }
    }
    async fn ticket(&self, provider: &str) -> Ticket {
        self.workspace
            .relay_ticket(&self.id, "task", provider, "bound")
            .await
            .unwrap()
    }
    async fn send(&self, ticket: &Ticket, body: Value) -> (Vec<Value>, Option<EngineError>) {
        let (send, mut receive) = mpsc::channel(128);
        let error = self
            .workspace
            .relay(ticket.id(), ticket.word(), body, &send)
            .await
            .err();
        drop(send);
        let mut events = Vec::new();
        while let Some(event) = receive.recv().await {
            let event = event.unwrap();
            assert_eq!(event["sequence_number"], events.len());
            events.push(event);
        }
        (events, error)
    }
    fn bills(&self) -> Vec<owo_git_domain::usage::Record> {
        Ledger::open(self.workspace.home())
            .unwrap()
            .records(0, now() + 1)
            .unwrap()
    }
}

fn request() -> Value {
    json!({"model":"other","stream":true,"store":false,"parallel_tool_calls":true,"tool_choice":"auto",
        "client_metadata":{"folder":"private","installation":"private"},"prompt_cache_key":"private",
        "unknown":"private","include":["reasoning.encrypted_content"],"reasoning":{"summary":"auto"},
        "input":[{"type":"message","role":"developer","content":[{"type":"input_text","text":"rules"}]},
        {"type":"message","role":"user","content":[{"type":"input_text","text":"question"}]}],
        "tools":[{"type":"function","name":"exec_command","strict":false,"parameters":{"type":"object"}},
        {"type":"namespace","name":"message_user","tools":[]}]})
}

fn call(id: &str, args: &str) -> Value {
    json!({"type":"function_call","call_id":id,"name":"exec_command","arguments":args})
}

fn native(items: &[Value]) -> Vec<Value> {
    let mut events = vec![json!({"type":"response.created","response":{"id":"r"}})];
    for (index, item) in items.iter().enumerate() {
        for kind in ["response.output_item.added", "response.output_item.done"] {
            events.push(json!({"type":kind,"output_index":index,"item":item}))
        }
    }
    events.push(json!({"type":"response.completed","response":{"id":"r","usage":{"input_tokens":8,"output_tokens":2}}}));
    events
}

fn calls() -> Vec<Value> {
    vec![
        json!({"choices":[{"delta":{"reasoning_content":"think ","tool_calls":[
            {"index":0,"id":"a","function":{"name":"exec_command","arguments":"{"}},
            {"index":1,"id":"b","function":{"name":"exec_command","arguments":"{"}}]}}]}),
        json!({"choices":[{"delta":{"reasoning_content":"again","tool_calls":[
            {"index":1,"function":{"arguments":"\"x\":2}"}},
            {"index":0,"function":{"arguments":"\"x\":1}"}}]},"finish_reason":"tool_calls"}]}),
        json!({"choices":[],"usage":{"prompt_tokens":20,"completion_tokens":4,"prompt_cache_hit_tokens":5}}),
    ]
}

#[tokio::test]
async fn chat_replays_ordered_calls_and_private_thoughts_without_leaking_client_metadata() {
    let server = fake_replies(vec![
        (200, SSE, stream_of(&calls())),
        (200, SSE, stream_of(&chat_reply("done"))),
    ])
    .await;
    let test = Test::new("deepseek", &server.url, AiPolicy::Allow).await;
    let ticket = test.ticket("deepseek").await;
    let (events, error) = test.send(&ticket, request()).await;
    assert_eq!(error, None);
    assert!(!json!(events).to_string().contains("think again"));
    let items = events.last().unwrap()["response"]["output"]
        .as_array()
        .unwrap();
    assert_eq!(items.len(), 2);
    let mut next = request();
    let input = next["input"].as_array_mut().unwrap();
    input.push(json!({"type":"reasoning","summary":[]}));
    for (index, item) in items.iter().enumerate() {
        let id = ["a", "b"][index];
        assert_eq!(item["call_id"], id);
        assert_ne!(item["id"], id);
        assert_eq!(item["arguments"], json!({"x":index+1}).to_string());
        input.push(item.clone());
    }
    input.push(json!({"type":"function_call_output","call_id":"a","output":"ok"}));
    input.push(json!({"type":"function_call_output","call_id":"b","output":[{"type":"input_image","image_url":"private"}]}));
    let (events, error) = test.send(&ticket, next).await;
    assert_eq!(error, None);
    assert_eq!(events.last().unwrap()["type"], "response.completed");
    assert!(events.iter().any(|e| e["delta"] == "done"));
    let (head, body) = server.last_request();
    assert!(head.contains(&secret()));
    assert!(!head.contains(ticket.word()));
    assert!(!head.contains("x-codex-"));
    assert!(!body.to_string().contains("private"));
    assert_eq!(body["model"], "bound");
    assert_eq!(body["parallel_tool_calls"], false);
    assert_eq!(body["tools"].as_array().unwrap().len(), 1);
    let messages = &body["messages"];
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[1]["role"], "user");
    assert_eq!(messages[2]["reasoning_content"], "think again");
    assert_eq!(messages[2]["tool_calls"][1]["id"], "b");
    assert_eq!(messages[3]["tool_call_id"], "a");
    assert_eq!(messages[4]["content"], "图片没有送出。");
    let bills = test.bills();
    assert_eq!(bills.len(), 2);
    assert_eq!(bills[0].feature, Feature::Task);
    assert_eq!(bills[0].provider, "deepseek");
    assert_eq!(bills[0].tokens.unwrap().cached, 5);
    assert!(bills[1].tokens.is_none());
}

#[tokio::test]
async fn native_keeps_roles_and_call_ids_and_waits_for_success() {
    let text = json!({"type":"message","id":"answer","role":"assistant","content":[{"type":"output_text","text":"done"}]});
    let server = fake_replies(vec![
        (200, SSE, stream_of(&native(&[call("x", "{}")]))),
        (200, SSE, stream_of(&native(&[text]))),
    ])
    .await;
    let test = Test::new("openai", &server.url, AiPolicy::Allow).await;
    let ticket = test.ticket("openai").await;
    let (events, error) = test.send(&ticket, request()).await;
    assert_eq!(error, None);
    assert_eq!(
        events.last().unwrap()["response"]["output"][0]["call_id"],
        "x"
    );
    let mut next = request();
    let history = next["input"].as_array_mut().unwrap();
    history.push(call("x", "{}"));
    history.push(json!({"type":"function_call_output","call_id":"x","output":"ok"}));
    let (events, error) = test.send(&ticket, next).await;
    assert_eq!(error, None);
    assert_eq!(
        events.last().unwrap()["response"]["output"][0]["content"][0]["text"],
        "done"
    );
    let body = server.body(1);
    assert_eq!(body["model"], "bound");
    assert_eq!(body["store"], false);
    assert_eq!(body["tools"].as_array().unwrap().len(), 1);
    assert_eq!(body["input"][0]["role"], "developer");
    assert_eq!(body["input"][3]["call_id"], "x");
    assert!(!body.to_string().contains("private"));
    assert_eq!(test.bills()[0].tokens.unwrap().input, 8);
}

#[tokio::test]
async fn broken_calls_and_missing_end_never_release_even_the_first_tool() {
    let mut bad = calls();
    bad[1]["choices"][0]["delta"]["tool_calls"][0]["function"]["arguments"] = json!("?");
    let mut unfinished = native(&[call("x", "{}")]);
    unfinished.pop();
    for (provider, body) in [
        (
            "openai",
            stream_of(&native(&[call("x", "{}"), call("y", "[")])),
        ),
        ("openai", stream_of(&unfinished)),
        ("deepseek", stream_of(&bad)),
        (
            "deepseek",
            stream_of(&calls()).replace("data: [DONE]\n\n", ""),
        ),
        ("deepseek", stream_of(&calls()[..1])),
        ("deepseek", "data: {".into()),
    ] {
        let server = fake_start(200, SSE, body).await;
        let test = Test::new(provider, &server.url, AiPolicy::Allow).await;
        let ticket = test.ticket(provider).await;
        let (events, error) = test.send(&ticket, request()).await;
        assert!(error.is_some());
        assert_eq!(events.last().unwrap()["type"], "response.failed");
        assert!(
            !events
                .iter()
                .any(|e| e["type"] == "response.completed" || e["item"]["type"] == "function_call")
        );
        assert_eq!(test.bills().len(), 1);
    }
}

#[tokio::test]
async fn refuses_state_and_invalid_history_before_connecting() {
    let server = fake_stream(&[]).await;
    let test = Test::new("openai", &server.url, AiPolicy::Allow).await;
    let ticket = test.ticket("openai").await;
    for field in [
        "previous_response_id",
        "store",
        "background",
        "context_management",
        "remote_compaction",
    ] {
        let mut body = request();
        body[field] = json!(true);
        let (_, error) = test.send(&ticket, body).await;
        assert_eq!(error.unwrap().detail, field);
    }
    for items in [
        vec![call("a", "{}")],
        vec![call("a", "{}"), call("a", "{}")],
        vec![json!({"type":"function_call_output","call_id":"missing","output":"ok"})],
    ] {
        let mut body = request();
        body["input"] = json!(items);
        assert_eq!(test.send(&ticket, body).await.1.unwrap().code, "relay_call");
    }
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn native_interleaving_and_completion_in_reverse_keep_output_indices() {
    let mut parts = Vec::new();
    let mut items = Vec::new();
    for (index, id) in ["a", "b"].into_iter().enumerate() {
        let mut item = call(id, "");
        item["id"] = json!(format!("item_{id}"));
        parts.push(json!({"type":"response.output_item.added","output_index":index,"item":item}));
        parts.push(json!({"type":"response.function_call_arguments.delta","output_index":index,"item_id":item["id"],"delta":"{"}));
        item["arguments"] = json!("{}");
        items.push(item);
    }
    for index in [1, 0] {
        let item = &items[index];
        parts.push(json!({"type":"response.function_call_arguments.delta","output_index":index,"item_id":item["id"],"delta":"}"}));
        parts.push(json!({"type":"response.function_call_arguments.done","output_index":index,"item_id":item["id"],"arguments":"{}"}));
        parts.push(json!({"type":"response.output_item.done","output_index":index,"item":item}));
    }
    parts.push(
        json!({"type":"response.completed","response":{"status":"completed","output":items}}),
    );
    let server = fake_stream(&parts).await;
    let test = Test::new("openai", &server.url, AiPolicy::Allow).await;
    let (events, error) = test.send(&test.ticket("openai").await, request()).await;
    assert_eq!(error, None);
    let ids: Vec<_> = events
        .iter()
        .filter(|e| e["type"] == "response.output_item.done")
        .map(|e| e["item"]["call_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["a", "b"]);
    assert_eq!(events.last().unwrap()["response"]["output"], json!(items));
    assert!(test.bills()[0].tokens.is_none());
}
