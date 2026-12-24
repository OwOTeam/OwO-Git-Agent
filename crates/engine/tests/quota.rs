//! How much credit is left, asked from a provider or worked out here.
#![allow(clippy::unwrap_used)]

mod common;

use common::server::FakeServer;
use owo_git_domain::quota::Level;
use owo_git_domain::usage::{Feature, Tokens};
use owo_git_engine::ai::{Connection, connect, find_provider};
use owo_git_engine::ledger::Ledger;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ProviderChange, QuotaChange, QuotaView, Workspace};
use serde_json::json;

const ONE: i64 = 1_000_000_000;

async fn use_provider(workspace: &Workspace, id: &str, url: &str) {
    let change = ProviderChange {
        base_url: url.to_owned(),
        model: String::new(),
        key: Some("test-key".to_owned()),
    };
    workspace.save_provider(id, change).await.unwrap();
}

async fn account(amount: &str) -> FakeServer {
    let infos = json!([
        { "currency": "USD", "total_balance": "0.00", "granted_balance": "0.00", "topped_up_balance": "0.00" },
        { "currency": "CNY", "total_balance": amount, "granted_balance": "0.00", "topped_up_balance": amount },
    ]);
    let body = json!({ "is_available": true, "balance_infos": infos }).to_string();
    FakeServer::start(200, "application/json", body).await
}

async fn only(workspace: &Workspace, refresh: bool) -> QuotaView {
    let mut all = workspace.quotas(refresh).await.unwrap();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

fn change(start: Option<i64>, threshold: Option<i64>, restart: bool) -> QuotaChange {
    QuotaChange {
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
    let full = account("50.00").await;
    // The models can be below another path.
    use_provider(&workspace, "deepseek", &format!("{}/beta", full.url)).await;
    let first = only(&workspace, false).await;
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
    let (head, _) = full.last_request();
    assert!(head.starts_with("get /user/balance "), "{head}");
    assert!(head.contains("bearer test-key"));
    // The answer is still fresh, so nobody is asked again.
    only(&workspace, false).await;
    assert_eq!(full.requests.lock().unwrap().len(), 1);
    only(&workspace, true).await;
    assert_eq!(full.requests.lock().unwrap().len(), 2);

    // The user decides what is low, also after a restart of the program.
    let choice = change(Some(100 * ONE), Some(60 * ONE), false);
    let changed = workspace.change_quota("deepseek", choice).await.unwrap();
    assert_eq!(changed.level, Some(Level::Low));
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let kept = only(&workspace, false).await;
    assert_eq!(
        (kept.start, kept.threshold),
        (Some(100 * ONE), Some(60 * ONE))
    );
    assert!(kept.own_start && kept.own_threshold);

    // A balance that cannot be asked for keeps the last answer and says why.
    let broken = FakeServer::start(503, "application/json", "{}".to_owned()).await;
    let address = ProviderChange {
        base_url: broken.url.clone(),
        model: String::new(),
        key: None,
    };
    workspace.save_provider("deepseek", address).await.unwrap();
    let old = only(&workspace, true).await;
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
    let choice = change(Some(5 * ONE), None, false);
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

    let wrong = change(Some(-1), None, false);
    let error = workspace
        .change_quota("anthropic", wrong)
        .await
        .unwrap_err();
    assert_eq!(error.code, "bad_request");
}
