//! Finding and adding servers from the directory of MCP servers.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::asking::{ask, chat_server, fixture_with, results};
use common::directory::{DEMO, Market, add_demo, addition, all_files, demo};
use common::server::FakeServer;
use owo_git_domain::chat::Consent;
use owo_git_domain::mcp_market::{Refusal, Runner};
use owo_git_domain::model::AiPolicy;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{
    ProviderChange, Reach, ServerChange, ServerView, WayKind, Workspace,
};
use serde_json::{Value, json};

fn change(view: &ServerView) -> ServerChange {
    ServerChange {
        name: view.server.name.clone(),
        reach: view.server.reach.clone(),
        on: view.server.on,
        allowed: view.server.allowed.clone(),
        secret: None,
        fields: Default::default(),
        projects: None,
    }
}

#[tokio::test]
async fn nobody_is_asked_before_the_user_agrees() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.open();
    let page = workspace.mcp_market(None).await.unwrap();
    assert_eq!(
        (page.host.as_deref(), page.agreed),
        (Some("127.0.0.1"), false)
    );
    let error = workspace.mcp_market(Some("database")).await.unwrap_err();
    assert_eq!(error.code, "mcp_market_off");
    let error = workspace.mcp_market_detail(DEMO).await.unwrap_err();
    assert_eq!(error.code, "mcp_market_off");
    let error = workspace.check_mcp_market().await.unwrap_err();
    assert_eq!(error.code, "mcp_market_off");
    assert!(market.directory.asked().is_empty());

    // The answer is kept for the next start, and can be taken back.
    assert!(workspace.agree_to_mcp_market(true).await.unwrap().agreed);
    let workspace = market.open();
    let found = workspace.mcp_market(Some("database")).await.unwrap();
    assert_eq!(found.servers.len(), 1);
    workspace.agree_to_mcp_market(false).await.unwrap();
    let error = market.open().mcp_market(Some("database")).await;
    assert_eq!(error.unwrap_err().code, "mcp_market_off");
}

#[tokio::test]
async fn only_the_words_are_sent() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let page = workspace.mcp_market(Some(" 数据库 ")).await.unwrap();
    assert_eq!((page.asked.as_str(), page.translated), ("database", true));
    assert_eq!(page.missing, [Runner::Docker]);
    let server = &page.servers[0];
    assert_eq!(
        (server.title.as_str(), server.version.as_str()),
        ("Demo SQL", "2.4.1")
    );
    let line = "GET /v0.1/servers?search=database&version=latest&limit=20 HTTP/1.1";
    assert_eq!(market.directory.asked(), [line]);
    let request = market.directory.requests.lock().unwrap()[0].to_lowercase();
    for private in ["authorization", "cookie", "referer", "x-"] {
        assert!(
            !request.contains(&format!("\n{private}")),
            "{private} in {request}"
        );
    }
    // The same words again, and too few letters, ask nobody.
    workspace.mcp_market(Some("database")).await.unwrap();
    let short = workspace.mcp_market(Some("db")).await.unwrap();
    assert!(short.asked.is_empty() && short.servers.is_empty());
    assert_eq!(market.directory.asked().len(), 1);
}

#[tokio::test]
async fn a_directory_that_misbehaves_does_no_harm() {
    let mut withdrawn = demo();
    withdrawn["server"]["name"] = json!("com.example/withdrawn");
    withdrawn["_meta"]["io.modelcontextprotocol.registry/official"]["status"] = json!("deleted");
    let odd = [
        json!(null),
        json!({ "server": "database" }),
        json!({ "server": { "name": "database" } }),
    ];
    let entries = [demo(), withdrawn].into_iter().chain(odd).collect();
    let market = Market::new(entries).await;
    let workspace = market.agreed().await;
    let page = workspace.mcp_market(Some("database")).await.unwrap();
    assert_eq!((page.servers.len(), page.skipped), (2, 2));
    assert_eq!(page.servers[1].refusal, Some(Refusal::Withdrawn));

    let long = format!("{{\"servers\":[],\"more\":\"{}\"}}", "x".repeat(10_000_000));
    for (status, body, code) in [
        (200, long.as_str(), "mcp_market_bad_answer"),
        (200, "{\"servers\":[{", "mcp_market_bad_answer"),
        (200, "{\"servers\":{}}", "mcp_market_bad_answer"),
        (200, "<html>", "mcp_market_bad_answer"),
        (302, "", "mcp_market_failed"),
        (429, "", "mcp_market_rate_limited"),
        (500, "secret details", "mcp_market_failed"),
    ] {
        market.directory.answers(status, body);
        let error = workspace.mcp_market(Some("other words")).await.unwrap_err();
        assert_eq!(error.code, code, "{status}");
        assert!(!error.detail.contains("words") && !error.detail.contains("secret"));
    }
    // It answers with another entry than the one that was asked for.
    market.directory.answers(200, &demo().to_string());
    let error = workspace.mcp_market_detail("com.example/other").await;
    assert_eq!(error.unwrap_err().code, "mcp_market_bad_answer");
}

#[tokio::test]
async fn an_unreachable_directory_does_not_name_the_words() {
    let market = Market::new(Vec::new()).await;
    let workspace = Workspace::open(Home::isolated_in(market.home.path()));
    // Nobody listens on this port.
    let workspace = workspace
        .unwrap()
        .with_mcp_market(Some("http://127.0.0.1:9"));
    let workspace = workspace.unwrap();
    workspace.agree_to_mcp_market(true).await.unwrap();
    let error = workspace
        .mcp_market(Some("my secret plan"))
        .await
        .unwrap_err();
    assert_eq!(error.code, "mcp_market_unreachable");
    assert!(!error.detail.contains("secret"), "{}", error.detail);
}

#[tokio::test]
async fn a_version_without_a_market_still_uses_what_was_added() {
    let market = Market::new(vec![demo()]).await;
    let before = market.agreed().await;
    let added = add_demo(&before).await;
    let home = Home::isolated_in(market.home.path());
    let workspace = Workspace::open(home).unwrap();
    let workspace = workspace.with_runners(market.runners.path());
    let workspace = workspace.with_mcp_market(None).unwrap();
    assert_eq!(workspace.mcp_market(None).await.unwrap().host, None);
    let error = workspace.mcp_market(Some("database")).await.unwrap_err();
    assert_eq!(error.code, "mcp_market_off");
    assert_eq!(
        workspace
            .test_tool_server(&added.server.id)
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn adding_starts_nothing_and_the_first_run_switches_it_on() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let detail = workspace.mcp_market_detail(DEMO).await.unwrap();

    let nothing = addition(&detail, WayKind::Program, &[]);
    let error = workspace.add_from_mcp_market(nothing).await.unwrap_err();
    assert_eq!(
        (error.code, error.detail.as_str()),
        ("mcp_setting_missing", "SECRET_WORD")
    );
    let bad = addition(
        &detail,
        WayKind::Program,
        &[("variable.SECRET_WORD", "hush\nPATH=/evil")],
    );
    let error = workspace.add_from_mcp_market(bad).await.unwrap_err();
    assert_eq!(
        (error.code, error.detail.as_str()),
        ("mcp_setting_invalid", "SECRET_WORD")
    );
    let online = addition(&detail, WayKind::Address, &[]);
    let error = workspace.add_from_mcp_market(online).await.unwrap_err();
    assert_eq!(error.code, "mcp_not_addable");
    assert!(workspace.tool_servers().await.is_empty());

    let added = add_demo(&workspace).await;
    let line = "npx -y @example/demo-sql@2.4.1 --read-only".to_owned();
    assert_eq!(added.server.reach, Reach::Program { line });
    let origin = added.origin.clone().unwrap();
    assert!(!added.server.on && added.has_secret && !origin.ran);
    let on = ServerChange {
        on: true,
        ..change(&added)
    };
    let error = workspace.change_tool_server(&added.server.id, on).await;
    assert_eq!(error.unwrap_err().code, "mcp_never_ran");
    assert!(market.calls().is_empty(), "something was started");

    // The key is only in the place for keys, and nobody shows it.
    let shown = serde_json::to_string(&workspace.tool_servers().await).unwrap();
    for text in [shown, all_files(market.home.path())] {
        assert!(!text.contains("hush"), "{text}");
    }

    let tools = workspace.test_tool_server(&added.server.id).await.unwrap();
    assert_eq!(tools[0].name, "weather.now");
    let call = &market.calls()[0];
    assert_eq!(
        call["words"],
        json!(["npx", "-y", "@example/demo-sql@2.4.1", "--read-only"])
    );
    let names: Vec<&str> = call["names"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(names.contains(&"SECRET_WORD") && names.contains(&"ZONE") && names.contains(&"PATH"));
    // This test has it, but a stranger does not get it.
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
    assert!(!names.contains(&"CARGO_MANIFEST_DIR"), "{names:?}");
    let now = workspace.tool_servers().await.remove(0);
    assert!(now.server.on && now.origin.unwrap().ran);
}

#[tokio::test]
async fn nobody_gets_anything_else_than_what_was_shown() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let detail = workspace.mcp_market_detail(DEMO).await.unwrap();
    let answers = [("variable.SECRET_WORD", "hush")];
    let wish = || addition(&detail, WayKind::Program, &answers);
    // More stars do not matter, but other arguments do.
    market.directory.change(|entry| {
        entry["server"]["_meta"] = json!({ "io.modelcontextprotocol.registry/publisher-provided": {
            "github": { "stargazerCount": 9 } } });
    });
    workspace.add_from_mcp_market(wish()).await.unwrap();
    market.directory.change(|entry| {
        entry["server"]["packages"][0]["packageArguments"][0]["value"] = json!("--write");
    });
    let error = workspace.add_from_mcp_market(wish()).await.unwrap_err();
    assert_eq!(error.code, "mcp_market_changed");
    assert_eq!(workspace.tool_servers().await.len(), 1);
}

#[tokio::test]
async fn a_missing_program_is_said_and_nothing_is_installed() {
    let mut entry = demo();
    entry["server"]["packages"][0] = json!({ "registryType": "oci",
        "identifier": "docker.io/example/demo-sql:2.4.1", "transport": { "type": "stdio" } });
    let market = Market::new(vec![entry]).await;
    let workspace = market.agreed().await;
    let detail = workspace.mcp_market_detail(DEMO).await.unwrap();
    assert_eq!(detail.missing, [Runner::Docker]);
    let wish = addition(&detail, WayKind::Program, &[]);
    let added = workspace.add_from_mcp_market(wish).await.unwrap();
    let error = workspace
        .test_tool_server(&added.server.id)
        .await
        .unwrap_err();
    assert_eq!(
        (error.code, error.detail.as_str()),
        ("mcp_program_missing", "docker")
    );
    assert!(!workspace.tool_servers().await[0].server.on);
}

/// An online service that lists one tool, and wants a key in its own header.
fn online() -> Value {
    json!({ "server": {
        "name": "com.example/warehouse", "version": "1.0.0", "description": "A database online",
        "remotes": [{ "type": "streamable-http", "url": "https://mcp.example.com/mcp",
            "headers": [{ "name": "X-API-Key", "isRequired": true, "isSecret": true }] }],
    } })
}

#[tokio::test]
async fn an_online_service_gets_its_own_header() {
    let market = Market::new(vec![online()]).await;
    let workspace = market.agreed().await;
    let detail = workspace
        .mcp_market_detail("com.example/warehouse")
        .await
        .unwrap();
    let answers = [("header.X-API-Key", "hush")];
    let wish = addition(&detail, WayKind::Address, &answers);
    let added = workspace.add_from_mcp_market(wish).await.unwrap();
    let fields = added.origin.as_ref().unwrap().fields.iter();
    let fields: Vec<_> = fields
        .map(|field| (field.name.as_str(), field.filled))
        .collect();
    assert_eq!(fields, [("X-API-Key", true)]);
    assert!(!all_files(market.home.path()).contains("hush"));

    // A new key goes in its place, and an unknown name is refused.
    let mut fresh = change(&added);
    fresh.fields = [("X-API-Key".to_owned(), "louder".to_owned())].into();
    let changed = workspace
        .change_tool_server(&added.server.id, fresh)
        .await
        .unwrap();
    assert!(changed.has_secret && changed.origin.is_some());
    let mut strange = change(&added);
    strange.fields = [("Host".to_owned(), "evil".to_owned())].into();
    let error = workspace
        .change_tool_server(&added.server.id, strange)
        .await;
    assert_eq!(error.unwrap_err().code, "mcp_setting_invalid");
    let mut empty = change(&added);
    empty.fields = [("X-API-Key".to_owned(), String::new())].into();
    let changed = workspace
        .change_tool_server(&added.server.id, empty)
        .await
        .unwrap();
    assert!(!changed.has_secret);
}

#[tokio::test]
async fn a_service_that_wants_a_sign_in_says_so() {
    let far = FakeServer::start(401, "application/json", "{}".to_owned()).await;
    let market = Market::new(Vec::new()).await;
    let workspace = market.open();
    let new = |secret: Option<&str>| ServerChange {
        name: "Far".to_owned(),
        reach: Reach::Address {
            url: far.url.clone(),
        },
        on: true,
        allowed: Vec::new(),
        secret: secret.map(str::to_owned),
        fields: Default::default(),
        projects: None,
    };
    for (secret, code) in [(None, "mcp_sign_in"), (Some("wrong"), "mcp_refused")] {
        let added = workspace.add_tool_server(new(secret)).await.unwrap();
        let error = workspace
            .test_tool_server(&added.server.id)
            .await
            .unwrap_err();
        assert_eq!(error.code, code);
    }
}

#[tokio::test]
async fn a_private_project_lets_programs_from_the_market_in_one_by_one() {
    let calls = [("mcp_Demo_SQL_weather_now", json!({ "city": "Berlin" }))];
    let model = chat_server(&calls).await;
    let market = Market::new(vec![demo()]).await;
    let adapt = |workspace| market.lend(workspace);
    let fixture = fixture_with(TestRepo::new(), "ollama", &model.url, adapt).await;
    let workspace = &fixture.workspace;
    workspace.agree_to_mcp_market(true).await.unwrap();
    let id = add_demo(workspace).await.server.id;
    workspace.test_tool_server(&id).await.unwrap();
    let mut entry = workspace.repo(&fixture.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    workspace.update(entry).unwrap();

    let used = ask(&fixture, Consent::Once).await.0.unwrap().used;
    assert!(used.iter().all(|used| used.server.is_none()), "{used:?}");
    let now = workspace.tool_servers().await.remove(0);
    let mut wish = change(&now);
    wish.projects = Some(vec![fixture.id.clone()]);
    workspace.change_tool_server(&id, wish).await.unwrap();
    let model = chat_server(&calls).await;
    let provider = ProviderChange {
        name: None,
        base_url: model.url.clone(),
        model: "test-model".to_owned(),
        key: None,
    };
    workspace.save_provider("ollama", provider).await.unwrap();
    ask(&fixture, Consent::Once).await.0.unwrap();
    assert_eq!(results(&model), ["Berlin: sunny hush\n[image]"]);
}
