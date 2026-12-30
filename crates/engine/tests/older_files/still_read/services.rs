//! Models, subscriptions and MCP servers. No keys: those are not in files.

use std::collections::BTreeMap;
use std::sync::Arc;

use owo_git_domain::plan::Plan;
use owo_git_domain::prices::Price;
use owo_git_domain::quota::Quota;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{
    PlanChange, Program, ProviderChange, QuotaChange, ServerChange, ToolServer, Workspace,
};
use serde_json::{Value, json};

use super::{Disk, LATER, knows_the_same, seen, with, without};
use crate::version_1_0_0::services as old;

type Map<T> = BTreeMap<String, T>;

#[tokio::test]
async fn providers_with_prices_and_balances() {
    let disk = Disk::new();
    let custom = json!({ "name": "Mine", "base_url": "http://127.0.0.1:9/v1", "model": "m",
        "keys": [{ "id": "k1", "alias": "Work" }], "key": "k1" });
    let providers = json!({ "providers": { "custom": custom } });
    let file = "providers.json";
    disk.knows_the_same::<old::ProviderSettings>(file, &providers, || disk.starts());
    let price = json!({ "input": 1, "cached": 2, "cache_write": 3, "output": 4 });
    knows_the_same::<Price, old::Price>(&price);
    let prices = json!({ "openai": { "a": price } });
    disk.put("prices.json", &prices);
    let quota = json!({ "off": true, "start": 9, "threshold": 2, "since": 1,
        "first": { "amount": 8, "currency": "CNY" }, "last": { "amount": 7, "currency": "CNY" },
        "checked_at": 3 });
    knows_the_same::<Quota, old::Quota>(&quota);
    disk.put("quotas.json", &json!({ "deepseek:CNY": quota }));

    let workspace = disk.open();
    let ollama = ProviderChange {
        name: None,
        base_url: "http://127.0.0.1:9".to_owned(),
        model: "gemma4".to_owned(),
        key: None,
    };
    workspace.save_provider("ollama", ollama).await.unwrap();
    let new = Price {
        input: 5,
        ..Price::default()
    };
    workspace.set_price("openai", "b", Some(new)).unwrap();
    let watched = QuotaChange {
        key: "main".to_owned(),
        currency: "USD".to_owned(),
        watched: true,
        start: Some(5),
        threshold: Some(1),
        restart: false,
    };
    // It is saved before anything else is worked out.
    let _ = workspace.change_quota("openai", watched).await;

    let read = disk.read::<old::ProviderSettings>(file);
    assert_eq!(read["providers"]["custom"], custom);
    assert_eq!(read["providers"]["ollama"]["model"], "gemma4");
    let read = disk.read::<Map<Map<old::Price>>>("prices.json");
    assert_eq!(
        (&read["openai"]["a"], &read["openai"]["b"]["input"]),
        (&price, &json!(5))
    );
    let read = disk.read::<Map<old::Quota>>("quotas.json");
    assert_eq!(
        (&read["deepseek:CNY"], &read["openai"]["start"]),
        (&quota, &json!(5))
    );
}

#[tokio::test]
async fn subscriptions() {
    let more = json!({
        "credits": { "unlimited": true, "left": "12", "spent": 3, "cap": 4, "currency": "USD" },
        "keep_session": 20, "keep_week": 12,
        "tier": { "asked_at": LATER, "name": "Google AI Pro", "session_id": "one" } });
    let window = json!({ "minutes": 300, "scope": "Gemini Models", "used": 9, "resets_at": LATER });
    let plan = json!({ "off": true, "threshold": 30, "windows": [window],
        "credits": more["credits"], "keep_session": 20, "keep_week": 12, "checked_at": 5 });
    knows_the_same::<Plan, old::Plan>(&plan);
    super::assert_complete::<old::MoreOfPlan>(&more);

    let disk = Disk::new();
    let first = without(&plan, &["credits", "keep_session", "keep_week"]);
    disk.put("plans.json", &json!({ "antigravity": first }));
    disk.put("plans.more.json", &json!({ "antigravity": more }));
    let reserve = json!({ "remind_only": false, "allowed_until": LATER,
        "notified": [[300, LATER]], "seen": [[10080, LATER]] });
    let reserves = json!({ "codex": reserve });
    let read = || disk.starts();
    disk.knows_the_same::<BTreeMap<old::Program, old::Reserve>>("reserves.json", &reserves, read);

    let workspace = disk.open();
    let change = PlanChange {
        threshold: Some(50),
        keep_week: Some(15),
        ..PlanChange::default()
    };
    let changed = workspace.change_plan(Program::Antigravity, &change).await;
    changed.unwrap();
    let change = PlanChange {
        stop_at_reserve: Some(false),
        ..PlanChange::default()
    };
    workspace
        .change_plan(Program::Codex, &change)
        .await
        .unwrap();

    let expected = seen::<old::Plan>(&with(&first, &[("/threshold", json!(50))]));
    let read = disk.read::<Map<old::Plan>>("plans.json");
    assert_eq!(read["antigravity"], expected);
    let expected = with(&more, &[("/keep_week", json!(15))]);
    let read = disk.read::<Map<old::MoreOfPlan>>("plans.more.json");
    assert_eq!(read["antigravity"], expected);
    let expected = with(&reserves, &[("/codex/remind_only", json!(true))]);
    let read = disk.read::<BTreeMap<old::Program, old::Reserve>>("reserves.json");
    assert_eq!(read, expected);
}

fn servers() -> [Value; 2] {
    let server = |id: &str, reach: Value| json!({ "id": id, "name": id, "reach": reach, "on": false, "allowed": ["search"] });
    [
        server("a", json!({ "kind": "program", "line": "npx docs" })),
        server(
            "b",
            json!({ "kind": "address", "url": "https://example.com/mcp" }),
        ),
    ]
}

#[tokio::test]
async fn mcp_servers() {
    for server in servers() {
        knows_the_same::<ToolServer, old::ToolServer>(&server);
    }
    let disk = Disk::new();
    disk.put("mcp.json", &json!(servers()));
    let origin = json!({ "name": "io.example/docs", "version": "1.2.0", "place": "npx docs",
        "ran": true, "fetched": true, "headers": ["X-Key"],
        "fields": [{ "name": "X-Key", "before": "Bearer ", "after": ";" }],
        "clear": { "MODE": "fast" }, "given": { "MODE": "fast" }, "projects": ["one"] });
    let more = json!({ "market": true, "servers": { "a": origin } });
    let file = "mcp.more.json";
    disk.knows_the_same::<old::MoreOfServers>(file, &more, || disk.starts());

    let workspace = disk.open();
    let change = ServerChange {
        name: Some("Docs".to_owned()),
        projects: [("two".to_owned(), true)].into(),
        ..ServerChange::default()
    };
    workspace.change_tool_server("a", change).await.unwrap();
    let expected = with(&json!(servers()), &[("/0/name", json!("Docs"))]);
    assert_eq!(disk.read::<Vec<old::ToolServer>>("mcp.json"), expected);
    let expected = with(&more, &[("/servers/a/projects", json!(["one", "two"]))]);
    assert_eq!(disk.read::<old::MoreOfServers>(file), expected);
}

#[test]
fn the_account_of_chatgpt() {
    let disk = Disk::new();
    let known = json!({ "client": "c", "subject": "s", "email": "ann@example.com" });
    let account = json!({ "host": "h", "known": known, "refused": "r" });
    let file = "chatgpt.json";
    let workspace = Workspace::open(Home::isolated_in(disk.0.path())).unwrap();
    // Nobody is there, but by the time it asks, the file is written.
    let workspace = Arc::new(workspace.with_chatgpt("http://127.0.0.1:9"));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let program = || runtime.block_on(workspace.chatgpt()).map(drop);
    disk.knows_the_same::<old::Remembered>(file, &account, program);

    let sign_in = runtime.block_on(workspace.chatgpt_sign_in(false));
    sign_in.unwrap_err();
    let expected = with(&account, &[("/refused", Value::Null)]);
    assert_eq!(disk.read::<old::Remembered>(file), expected);
}
