//! Newer versions of servers from the directory.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::directory::{DEMO, Market, add_demo, addition, answers, demo};
use owo_git_domain::mcp_market::Refusal;
use owo_git_engine::workspace::{
    Agreement, MarketUpdate, News, Reach, ServerChange, ServerView, UpdateShown, WayKind, Workspace,
};
use serde_json::{Value, json};

/// The same entry one version later, with one more setting that is needed.
fn publish(entry: &mut Value) {
    let server = &mut entry["server"];
    server["version"] = json!("2.5.0");
    let package = &mut server["packages"][0];
    package["version"] = json!("2.5.0");
    let variables = package["environmentVariables"].as_array_mut().unwrap();
    variables.retain(|variable| variable["name"] != "ZONE");
    variables.push(json!({ "name": "MODE", "value": "careful" }));
    variables.push(json!({ "name": "TEAM", "isRequired": true }));
}

async fn show(
    workspace: &Workspace,
    id: &str,
    update: &MarketUpdate,
    list: &[(&str, &str)],
) -> UpdateShown {
    let shown = workspace.show_mcp_market_update(id, &update.hash, answers(list));
    shown.await.unwrap()
}

fn agree(update: &MarketUpdate, shown: &UpdateShown, list: &[(&str, &str)]) -> Agreement {
    Agreement {
        hash: update.hash.clone(),
        seen: shown.shown.seen.clone(),
        answers: answers(list),
    }
}

/// Allows a tool for good, as an answer in "Ask AI" would.
fn allow(market: &Market) {
    let path = market.home.path().join("mcp.json");
    let mut file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    file["content"][0]["allowed"] = json!(["weather.now"]);
    std::fs::write(&path, file.to_string()).unwrap();
}

#[tokio::test]
async fn a_newer_version_is_shown_first_and_asks_again() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    workspace.test_tool_server(&id).await.unwrap();
    drop(workspace);
    allow(&market);
    let workspace = market.open();
    let private = ServerChange {
        projects: [("private".to_owned(), true)].into(),
        ..ServerChange::default()
    };
    workspace.change_tool_server(&id, private).await.unwrap();

    // Nothing is looked for by itself.
    let before = market.directory.asked().len();
    let view = workspace.check_mcp_market().await.unwrap().remove(0);
    assert_eq!(view.origin.unwrap().news, None);
    let asked = market.directory.asked();
    let line = "GET /v0.1/servers/io.github.example%2Fdemo-sql/versions/latest HTTP/1.1";
    assert_eq!(asked[before..], [line]);
    let error = workspace.mcp_market_update(&id).await.unwrap_err();
    assert_eq!(error.code, "no_update");

    market.directory.change(publish);
    let view = workspace.check_mcp_market().await.unwrap().remove(0);
    let news = Some(News::Newer("2.5.0".to_owned()));
    assert_eq!(view.origin.unwrap().news, news);
    let update = workspace.mcp_market_update(&id).await.unwrap();
    let place = "npx -y @example/demo-sql@2.4.1 --read-only";
    assert_eq!(update.now.place, place);
    assert_eq!(update.now.with, ["SECRET_WORD=•••", "ZONE=eu"]);
    // The old key is still there, so only the new setting is asked about. What
    // the entry sets by itself is shown, too.
    let first = show(&workspace, &id, &update, &[]).await;
    let then = "npx -y @example/demo-sql@2.5.0 --read-only";
    assert_eq!(first.shown.shown.place, then);
    let with = ["SECRET_WORD=•••", "MODE=careful", "TEAM={TEAM}"];
    assert_eq!(first.shown.shown.with, with);
    let names: Vec<&str> = first.settings.iter().map(|it| it.name.as_str()).collect();
    assert_eq!((names, &first.elsewhere), (vec!["TEAM"], &None));
    assert!(
        !serde_json::to_string(&(&update, &first))
            .unwrap()
            .contains("hush")
    );

    let code = async |wish: Agreement| {
        let error = workspace.update_from_mcp_market(&id, wish).await;
        error.unwrap_err().code
    };
    let team = [("variable.TEAM", "blue")];
    let shown = show(&workspace, &id, &update, &team).await;
    let mut old = agree(&update, &shown, &team);
    old.hash = "old".to_owned();
    assert_eq!(code(old).await, "mcp_market_changed");
    assert_eq!(
        code(agree(&update, &first, &[])).await,
        "mcp_setting_missing"
    );
    // Whoever agreed to something else has not agreed to this.
    assert_eq!(
        code(agree(&update, &first, &team)).await,
        "mcp_market_changed"
    );
    let same = workspace.tool_servers().await.remove(0);
    assert_eq!(same.server.allowed, ["weather.now"]);
    let calls = market.calls().len();

    let wish = agree(&update, &shown, &team);
    let now = workspace.update_from_mcp_market(&id, wish).await.unwrap();
    let line = then.to_owned();
    assert_eq!(now.server.reach, Reach::Program { line });
    // The same name can now stand for something else.
    assert!(now.server.allowed.is_empty() && now.server.on);
    let origin = now.origin.unwrap();
    assert_eq!((origin.version.as_str(), origin.news), ("2.5.0", None));
    assert_eq!(origin.with, shown.shown.shown.with);
    assert_eq!(origin.projects, ["private"]);
    assert_eq!(market.calls().len(), calls, "updating started something");
    workspace.test_tool_server(&id).await.unwrap();
    let call = market.calls().pop().unwrap();
    assert_eq!(call["words"][2], "@example/demo-sql@2.5.0");
    let names = call["names"].to_string();
    assert!(names.contains("SECRET_WORD") && names.contains("TEAM") && !names.contains("ZONE"));
}

/// The key belongs to the server it was given to.
#[tokio::test]
async fn a_key_does_not_follow_a_server_to_another_address() {
    let mut entry = demo();
    let server = &mut entry["server"];
    server.as_object_mut().unwrap().remove("packages");
    server["remotes"] = json!([{ "type": "streamable-http", "url": "https://one.example.com/mcp",
        "headers": [{ "name": "X-API-Key", "isRequired": true, "isSecret": true }] }]);
    let market = Market::new(vec![entry]).await;
    let workspace = market.agreed().await;
    let detail = workspace.mcp_market_detail(DEMO).await.unwrap();
    let key = [("header.X-API-Key", "hush")];
    let wish = addition(&workspace, &detail, WayKind::Address, &key);
    let id = workspace.add_from_mcp_market(wish).await.unwrap().server.id;

    for (version, address, elsewhere) in [
        ("2.5.0", "https://one.example.com/v2", None),
        (
            "2.6.0",
            "https://two.example.com/v2",
            Some("two.example.com"),
        ),
    ] {
        market.directory.change(|entry| {
            entry["server"]["version"] = json!(version);
            entry["server"]["remotes"][0]["url"] = json!(address);
        });
        let update = workspace.mcp_market_update(&id).await.unwrap();
        let shown = show(&workspace, &id, &update, &[]).await;
        assert_eq!(shown.shown.shown.place, address);
        assert_eq!(shown.elsewhere.as_deref(), elsewhere);
        if elsewhere.is_none() {
            assert!(shown.settings.is_empty());
            let wish = agree(&update, &shown, &[]);
            workspace.update_from_mcp_market(&id, wish).await.unwrap();
            continue;
        }
        assert_eq!(shown.settings[0].name, "X-API-Key");
        assert_eq!(shown.shown.shown.with, ["X-API-Key: {X-API-Key}"]);
        let wish = agree(&update, &shown, &[]);
        let error = workspace.update_from_mcp_market(&id, wish).await;
        assert_eq!(error.unwrap_err().code, "mcp_setting_missing");
        let keys = || std::fs::read_to_string(market.home.path().join("keys.json")).unwrap();
        assert!(keys().contains("hush"));

        let fresh = [("header.X-API-Key", "another")];
        let shown = show(&workspace, &id, &update, &fresh).await;
        let wish = agree(&update, &shown, &fresh);
        workspace.update_from_mcp_market(&id, wish).await.unwrap();
        assert!(!keys().contains("hush") && keys().contains("another"));
    }
}

#[tokio::test]
async fn says_when_the_directory_took_a_server_back() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    let news = async || {
        let views: Vec<ServerView> = workspace.check_mcp_market().await.unwrap();
        views[0].origin.clone().unwrap().news
    };
    // Only this version is gone. The latest one is then an older one.
    market
        .directory
        .change(|entry| entry["server"]["version"] = json!("2.3.9"));
    assert_eq!(news().await, Some(News::Withdrawn));
    let error = workspace.mcp_market_update(&id).await.unwrap_err();
    assert_eq!(error.code, "no_update");
    market.directory.change(|entry| {
        entry["server"]["version"] = json!("2.4.1");
    });
    assert_eq!(news().await, None);
    market.directory.change(|entry| {
        entry["_meta"]["io.modelcontextprotocol.registry/official"]["status"] = json!("deleted");
    });
    assert_eq!(news().await, Some(News::Withdrawn));
    market.directory.entries.lock().unwrap().clear();
    assert_eq!(news().await, Some(News::Gone));
    let error = workspace.mcp_market_update(&id).await.unwrap_err();
    assert_eq!(error.code, "unknown_market_server");
    // It stays on the list. Only the user takes it off.
    assert_eq!(workspace.tool_servers().await.len(), 1);
    workspace.remove_tool_server(&id).await.unwrap();
    assert!(workspace.check_mcp_market().await.unwrap().is_empty());
}

/// The second one may be the one that was taken back because it is harmful.
#[tokio::test]
async fn one_server_that_cannot_be_checked_does_not_hide_the_others() {
    let names = ["io.example/one", "io.example/two", "io.example/three"];
    let entries = names.map(|name| {
        let mut entry = demo();
        entry["server"]["name"] = json!(name);
        entry
    });
    let market = Market::new(entries.to_vec()).await;
    let workspace = market.agreed().await;
    for name in names {
        let detail = workspace.mcp_market_detail(name).await.unwrap();
        let key = [("variable.SECRET_WORD", "hush")];
        let wish = addition(&workspace, &detail, WayKind::Program, &key);
        workspace.add_from_mcp_market(wish).await.unwrap();
    }
    for entry in &mut market.directory.entries.lock().unwrap()[1..] {
        entry["server"]["version"] = json!("2.5.0");
    }
    let news = async || {
        let views: Vec<ServerView> = workspace.check_mcp_market().await.unwrap();
        let news = views.into_iter().map(|view| view.origin.unwrap().news);
        news.collect::<Vec<_>>()
    };
    let newer = || Some(News::Newer("2.5.0".to_owned()));
    for (status, body) in [(200, "{}"), (200, "no JSON"), (500, "{}"), (429, "{}")] {
        let odd = vec![(names[0].to_owned(), status, body.to_owned())];
        *market.directory.odd.lock().unwrap() = odd;
        assert_eq!(
            news().await,
            [Some(News::Unknown), newer(), newer()],
            "{status} {body}"
        );
    }
    // What is known about one is not forgotten because of a bad moment.
    let odd = vec![(names[1].to_owned(), 500, String::new())];
    *market.directory.odd.lock().unwrap() = odd;
    assert_eq!(news().await, [None, newer(), newer()]);
    // Only if nobody could be asked about, that is a problem.
    market.directory.answers(500, "");
    assert!(workspace.check_mcp_market().await.is_err());
}

#[tokio::test]
async fn a_newer_version_that_cannot_be_used_says_why() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    market.directory.change(|entry| {
        entry["server"]["version"] = json!("3.0.0");
        entry["server"]["packages"][0]["version"] = json!("latest");
    });
    let update = workspace.mcp_market_update(&id).await.unwrap();
    assert_eq!(update.refusal, Some(Refusal::NoVersion));
    let shown = workspace.show_mcp_market_update(&id, &update.hash, answers(&[]));
    assert_eq!(shown.await.unwrap_err().code, "mcp_not_addable");
    let wish = Agreement {
        hash: update.hash,
        seen: String::new(),
        answers: answers(&[]),
    };
    let error = workspace.update_from_mcp_market(&id, wish).await;
    assert_eq!(error.unwrap_err().code, "mcp_not_addable");
}

/// A second window still shows what was there before the update.
#[tokio::test]
async fn an_old_window_brings_nothing_back() {
    let market = Market::new(vec![demo()]).await;
    let workspace = market.agreed().await;
    let id = add_demo(&workspace).await.server.id;
    workspace.test_tool_server(&id).await.unwrap();
    drop(workspace);
    allow(&market);
    let workspace = market.open();
    let old = workspace.tool_servers().await.remove(0);
    market.directory.change(publish);
    let team = [("variable.TEAM", "blue")];
    let update = workspace.mcp_market_update(&id).await.unwrap();
    let shown = show(&workspace, &id, &update, &team).await;
    let wish = agree(&update, &shown, &team);
    let new = workspace.update_from_mcp_market(&id, wish).await.unwrap();

    // Its switch says only what was switched.
    for on in [false, true] {
        let switch = ServerChange {
            on: Some(on),
            ..ServerChange::default()
        };
        let now = workspace.change_tool_server(&id, switch).await.unwrap();
        assert_eq!((&now.server.reach, now.server.on), (&new.server.reach, on));
        assert!(now.server.allowed.is_empty());
        let (now, new) = (now.origin.unwrap(), new.origin.as_ref().unwrap());
        assert_eq!(
            (now.version, now.with),
            (new.version.clone(), new.with.clone())
        );
    }

    // Another command is refused, and everything else in that request with it.
    let back = ServerChange {
        name: Some("Mine".to_owned()),
        reach: Some(old.server.reach),
        ..ServerChange::default()
    };
    let error = workspace.change_tool_server(&id, back).await.unwrap_err();
    assert_eq!(error.code, "mcp_from_market");
    let now = workspace.tool_servers().await.remove(0);
    assert_eq!(now.server.name, new.server.name);
    assert!(now.origin.is_some() && now.has_secret);
    // It is still a stranger, and does not get what is in the environment.
    workspace.test_tool_server(&id).await.unwrap();
    let names = market.calls().pop().unwrap()["names"].to_string();
    assert!(!names.contains("CARGO"), "{names}");
    // A page that sends permissions, as the old one did, is not understood.
    let whole = json!({ "on": true, "allowed": ["weather.now"] });
    assert!(serde_json::from_value::<ServerChange>(whole).is_err());
}
