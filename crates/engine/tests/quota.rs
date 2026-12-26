//! How much credit is left, asked from a provider or worked out here.
#![allow(clippy::unwrap_used)]

mod common;

use common::server::FakeServer;
use owo_git_domain::quota::Level;
use owo_git_domain::usage::{Feature, Tokens};
use owo_git_engine::ai::{Connection, connect, find_provider};
use owo_git_engine::ledger::Ledger;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewKey, ProviderChange, QuotaChange, QuotaView, Workspace};
use serde_json::json;

const ONE: i64 = 1_000_000_000;

async fn use_provider(workspace: &Workspace, id: &str, url: &str) {
    let change = ProviderChange {
        name: None,
        base_url: url.to_owned(),
        model: String::new(),
        key: Some("test-key".to_owned()),
    };
    workspace.save_provider(id, change).await.unwrap();
}

async fn account(yuan: &str, dollars: &str) -> FakeServer {
    let info = |currency: &str, amount: &str| json!({ "currency": currency, "total_balance": amount, "granted_balance": "0.00", "topped_up_balance": amount });
    let infos = [info("CNY", yuan), info("USD", dollars)];
    let body = json!({ "is_available": true, "balance_infos": infos }).to_string();
    FakeServer::start(200, "application/json", body).await
}

async fn only(workspace: &Workspace, refresh: bool) -> QuotaView {
    let mut all = workspace.quotas(refresh).await.unwrap();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

/// What is left in yuan and in dollars.
async fn both(workspace: &Workspace, refresh: bool) -> [QuotaView; 2] {
    let all = workspace.quotas(refresh).await.unwrap();
    let both: [QuotaView; 2] = all.try_into().unwrap();
    assert_eq!([&both[0].currency, &both[1].currency], ["CNY", "USD"]);
    both
}

fn change(
    currency: &str,
    start: Option<i64>,
    threshold: Option<i64>,
    restart: bool,
) -> QuotaChange {
    QuotaChange {
        key: "main".to_owned(),
        currency: currency.to_owned(),
        watched: true,
        start,
        threshold,
        restart,
    }
}

#[tokio::test]
async fn a_provider_that_tells_its_balance_is_asked() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let full = account("50.00", "0.00").await;
    // The models can be below another path.
    use_provider(&workspace, "deepseek", &format!("{}/beta", full.url)).await;
    let [first, unused] = both(&workspace, false).await;
    assert!(first.reported && first.watched && !first.own_start);
    assert_eq!(
        (first.currency.as_str(), first.left),
        ("CNY", Some(50 * ONE))
    );
    assert_eq!(
        (first.start, first.threshold),
        (Some(50 * ONE), Some(10 * ONE))
    );
    assert_eq!(first.level, Some(Level::Ok));
    // Nobody ever paid in dollars, which is no reason to warn.
    assert_eq!((unused.left, unused.level), (Some(0), None));
    let (head, _) = full.last_request();
    assert!(head.starts_with("get /user/balance "), "{head}");
    assert!(head.contains("bearer test-key"));
    // The answer is still fresh, so nobody is asked again.
    both(&workspace, false).await;
    assert_eq!(full.requests.lock().unwrap().len(), 1);
    both(&workspace, true).await;
    assert_eq!(full.requests.lock().unwrap().len(), 2);

    // The user decides what is low, also after a restart of the program.
    let choice = change("CNY", Some(100 * ONE), Some(60 * ONE), false);
    let changed = workspace.change_quota("deepseek", choice).await.unwrap();
    assert_eq!(changed.level, Some(Level::Low));
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let [kept, other] = both(&workspace, false).await;
    assert_eq!(
        (kept.start, kept.threshold),
        (Some(100 * ONE), Some(60 * ONE))
    );
    assert!(kept.own_start && kept.own_threshold && !other.own_start);

    // A balance that cannot be asked for keeps the last answer and says why.
    let broken = FakeServer::start(503, "application/json", "{}".to_owned()).await;
    let address = ProviderChange {
        name: None,
        base_url: broken.url.clone(),
        model: String::new(),
        key: None,
    };
    workspace.save_provider("deepseek", address).await.unwrap();
    let [old, _] = both(&workspace, true).await;
    assert_eq!(
        (old.left, old.error),
        (Some(50 * ONE), Some("ai_unavailable"))
    );
    // Another key can belong to another account.
    use_provider(&workspace, "deepseek", &broken.url).await;
    assert_eq!(only(&workspace, true).await.left, None);
}

#[tokio::test]
async fn otherwise_the_cost_is_taken_off_what_the_user_entered() {
    let home = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(home.path());
    let workspace = Workspace::open(home.clone()).unwrap();
    use_provider(&workspace, "anthropic", "https://api.anthropic.com").await;
    let unknown = only(&workspace, true).await;
    assert!(!unknown.reported);
    assert_eq!(
        (unknown.left, unknown.level, unknown.start),
        (None, None, None)
    );

    let spend = |model: &str| {
        let spec = find_provider("anthropic").unwrap();
        let model = connect(Connection {
            base_url: spec.base_url.to_owned(),
            model: model.to_owned(),
            key: Some("key".to_owned()),
            key_id: "main".to_owned(),
            spec,
        })
        .unwrap();
        let ledger = Ledger::open(&home).unwrap();
        let mut entry = ledger.begin(&model, "", Feature::Chat);
        entry.bill.reached = true;
        entry.bill.tokens = Some(Tokens {
            input: 1_000_000,
            ..Tokens::default()
        });
    };
    let choice = change("USD", Some(5 * ONE), None, false);
    let set = workspace.change_quota("anthropic", choice).await.unwrap();
    assert_eq!((set.left, set.level), (Some(5 * ONE), Some(Level::Ok)));
    assert_eq!((set.currency.as_str(), set.threshold), ("USD", Some(ONE)));
    spend("claude-sonnet-5-6");
    spend("a-model-nobody-knows");
    let used = only(&workspace, false).await;
    assert_eq!((used.left, used.unpriced), (Some(3 * ONE), 1));
    spend("claude-sonnet-5-6");
    assert_eq!(only(&workspace, false).await.level, Some(Level::Low));
    spend("claude-sonnet-5-6");
    let gone = only(&workspace, false).await;
    assert_eq!((gone.left, gone.level), (Some(-ONE), Some(Level::Empty)));

    let wrong = change("USD", Some(-1), None, false);
    let error = workspace
        .change_quota("anthropic", wrong)
        .await
        .unwrap_err();
    assert_eq!(error.code, "bad_request");
}

fn key(alias: &str, key: &str) -> NewKey {
    NewKey {
        alias: alias.to_owned(),
        key: key.to_owned(),
    }
}

#[tokio::test]
async fn each_key_and_each_currency_has_its_own_credit() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let server = account("50.00", "8.00").await;
    use_provider(&workspace, "deepseek", &server.url).await;
    let view = workspace.add_key("deepseek", key(" Second  account ", "other-key"));
    let keys = view.await.unwrap().keys;
    assert_eq!(
        (keys[1].alias.as_str(), keys[1].used),
        ("Second account", false)
    );

    let all = workspace.quotas(false).await.unwrap();
    let names = |view: &QuotaView| (view.alias.clone(), view.currency.clone(), view.used);
    let expect = |alias: &str, currency: &str, used| (alias.to_owned(), currency.to_owned(), used);
    assert_eq!(
        all.iter().map(names).collect::<Vec<_>>(),
        [
            expect("", "CNY", true),
            expect("", "USD", true),
            expect("Second account", "CNY", false),
            expect("Second account", "USD", false),
        ]
    );
    // Each key asked for itself.
    let heads = server.requests.lock().unwrap().clone();
    assert!(heads[0].contains("Bearer test-key") || heads[0].contains("bearer test-key"));
    assert!(heads[1].contains("Bearer other-key") || heads[1].contains("bearer other-key"));

    // A limit for the dollars of one key changes nothing else.
    let limit = QuotaChange {
        key: keys[1].id.clone(),
        ..change("USD", None, Some(9 * ONE), false)
    };
    let low = workspace.change_quota("deepseek", limit).await.unwrap();
    assert_eq!(low.level, Some(Level::Low));
    let levels: Vec<_> = workspace.quotas(false).await.unwrap();
    let levels: Vec<_> = levels.iter().map(|view| view.level).collect();
    let ok = Some(Level::Ok);
    assert_eq!(levels, [ok, ok, ok, Some(Level::Low)]);
    for (id, currency) in [("main", "EUR"), ("nobody", "USD")] {
        let wrong = QuotaChange {
            key: id.to_owned(),
            ..change(currency, None, None, false)
        };
        let error = workspace.change_quota("deepseek", wrong).await.unwrap_err();
        assert_eq!(error.code, "bad_request");
    }

    // What is known about a key goes with it.
    workspace.remove_key("deepseek", &keys[1].id).await.unwrap();
    both(&workspace, false).await;
    let saved = std::fs::read_to_string(home.path().join("quotas.json")).unwrap();
    assert!(!saved.contains(&keys[1].id));
}

#[tokio::test]
async fn an_account_without_any_money_is_empty() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let server = account("0.00", "0.00").await;
    use_provider(&workspace, "deepseek", &server.url).await;
    let both = both(&workspace, false).await;
    assert!(both.iter().all(|view| view.level == Some(Level::Empty)));
}

#[tokio::test]
async fn a_balance_from_before_there_were_currencies_is_kept() {
    let home = tempfile::tempdir().unwrap();
    let amount = json!({ "amount": 40 * ONE, "currency": "CNY" });
    let old = json!({ "schema_version": 1, "content": { "deepseek": {
        "off": false, "start": 90 * ONE, "threshold": null, "since": 5,
        "first": amount, "last": amount, "checked_at": 7
    } } });
    std::fs::write(home.path().join("quotas.json"), old.to_string()).unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let server = account("30.00", "2.00").await;
    use_provider(&workspace, "deepseek", &server.url).await;
    let [yuan, dollars] = both(&workspace, false).await;
    assert_eq!((yuan.start, yuan.left), (Some(90 * ONE), Some(30 * ONE)));
    assert_eq!(
        (dollars.start, dollars.left),
        (Some(2 * ONE), Some(2 * ONE))
    );
}
