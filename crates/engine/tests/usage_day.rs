//! Looking back at one day: the usage, and what happened to the credit.
#![allow(clippy::unwrap_used)]

mod common;

use common::server::FakeServer;
use owo_git_domain::time::rfc3339;
use owo_git_domain::zone::Zone;
use owo_git_engine::ledger::now;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{DayCredit, NewKey, ProviderChange, Workspace};
use serde_json::{Value, json};

const ONE: i64 = 1_000_000_000;
const DAY: i64 = 24 * 60 * 60;

fn day(at: i64) -> String {
    rfc3339(at)[..10].to_owned()
}

async fn account(yuan: &str) -> FakeServer {
    let info = |currency: &str, amount: &str| json!({ "currency": currency, "total_balance": amount, "granted_balance": "0.00", "topped_up_balance": amount });
    let infos = [info("CNY", yuan), info("USD", "0.00")];
    let body = json!({ "is_available": true, "balance_infos": infos }).to_string();
    FakeServer::start(200, "application/json", body).await
}

async fn use_deepseek(workspace: &Workspace, url: &str, key: Option<&str>) {
    let change = ProviderChange {
        name: None,
        base_url: url.to_owned(),
        model: String::new(),
        key: key.map(str::to_owned),
    };
    workspace.save_provider("deepseek", change).await.unwrap();
}

fn amounts(credit: &DayCredit) -> [i64; 4] {
    [credit.before, credit.after, credit.used, credit.added]
}

/// Writes lines as the program does.
fn write_lines(home: &std::path::Path, folder: &str, lines: &[Value]) {
    std::fs::create_dir_all(home.join(folder)).unwrap();
    for line in lines {
        let month = &rfc3339(line["at"].as_i64().unwrap())[..7];
        let file = home.join(folder).join(format!("{month}.jsonl"));
        let old = std::fs::read_to_string(&file).unwrap_or_default();
        std::fs::write(file, format!("{old}{line}\n")).unwrap();
    }
}

#[tokio::test]
async fn remembers_what_a_provider_said_was_left() {
    let folder = tempfile::tempdir().unwrap();
    let seen = |at: i64, amount: i64| {
        json!({
        "at": at, "provider": "deepseek", "key": "main", "currency": "CNY", "amount": amount })
    };
    let today = now().div_euclid(DAY) * DAY;
    let earlier = today - 10 * DAY;
    let lines = [
        seen(earlier - 60, 90 * ONE),
        seen(earlier + 60, 80 * ONE),
        seen(earlier + 120, 100 * ONE),
    ];
    write_lines(folder.path(), "credit", &lines);

    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    let full = account("50.00").await;
    use_deepseek(&workspace, &full.url, Some("test-key")).await;
    workspace.quotas(true).await.unwrap();
    let less = account("48.40").await;
    use_deepseek(&workspace, &less.url, None).await;
    workspace.quotas(true).await.unwrap();
    let view = workspace
        .usage_day(&day(now()), &Zone::default(), false)
        .await
        .unwrap();
    // The dollars of an account that only has yuan are not worth a line.
    let [credit] = &view.credit[..] else {
        panic!("{:?}", view.credit)
    };
    assert!(credit.reported);
    assert_eq!(
        (credit.name.as_str(), credit.currency.as_str()),
        ("DeepSeek", "CNY")
    );
    let left = 48 * ONE + ONE / 10 * 4;
    assert_eq!(amounts(credit), [50 * ONE, left, 50 * ONE - left, 0]);

    // The next key belongs to another account, so the difference is no usage.
    let other = account("9.00").await;
    use_deepseek(&workspace, &other.url, Some("other-key")).await;
    workspace.quotas(true).await.unwrap();
    let view = workspace
        .usage_day(&day(now()), &Zone::default(), false)
        .await
        .unwrap();
    assert_eq!(
        amounts(&view.credit[0]),
        [50 * ONE, 9 * ONE, 50 * ONE - left, 0]
    );
    // A second key has a line of its own.
    let key = NewKey {
        alias: "Work".to_owned(),
        key: "work-key".to_owned(),
    };
    workspace.add_key("deepseek", key).await.unwrap();
    workspace.quotas(true).await.unwrap();
    let view = workspace
        .usage_day(&day(now()), &Zone::default(), false)
        .await
        .unwrap();
    let names: Vec<_> = view.credit.iter().map(|item| item.alias.as_str()).collect();
    assert_eq!((names.len(), names.contains(&"Work")), (2, true));

    // What was written before the program started counts, too.
    let view = workspace
        .usage_day(&day(earlier), &Zone::default(), false)
        .await
        .unwrap();
    assert_eq!(
        amounts(&view.credit[0]),
        [90 * ONE, 100 * ONE, 10 * ONE, 20 * ONE]
    );
    let nothing = workspace
        .usage_day(&day(earlier + DAY), &Zone::default(), false)
        .await
        .unwrap();
    assert!(nothing.credit.is_empty());
    // Agents have accounts of their own, so nothing there belongs to them.
    let agents = workspace
        .usage_day(&day(now()), &Zone::default(), true)
        .await
        .unwrap();
    assert!(agents.credit.is_empty() && agents.usage.total.requests == 0);
}

#[tokio::test]
async fn otherwise_the_cost_until_then_is_taken_off() {
    let folder = tempfile::tempdir().unwrap();
    let today = now().div_euclid(DAY) * DAY;
    let begun = today - 3 * DAY;
    let used = |at: i64, cost: i64| {
        json!({ "at": at, "project": "", "provider": "anthropic", "model": "claude-sonnet-5-6",
                "local": false, "feature": "chat", "cost": cost,
                "tokens": { "input": 10, "cached": 4, "cache_write": 0, "output": 5 } })
    };
    let lines = [
        used(begun - 5, 7 * ONE),
        used(begun + 5, ONE),
        used(begun + DAY + 5, 2 * ONE),
    ];
    write_lines(folder.path(), "usage", &lines);
    let quota = json!({ "schema_version": 1, "content": { "anthropic": {
        "off": false, "start": 20 * ONE, "threshold": null, "since": begun,
        "first": null, "last": null, "checked_at": 0
    } } });
    std::fs::write(folder.path().join("quotas.json"), quota.to_string()).unwrap();

    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    let view = workspace
        .usage_day(&day(begun + DAY), &Zone::default(), false)
        .await
        .unwrap();
    assert_eq!(
        (view.usage.from.clone(), view.usage.days.len()),
        (day(begun + DAY), 1)
    );
    assert_eq!((view.usage.total.input, view.usage.total.cached), (14, 4));
    assert_eq!(view.usage.total.cost, 2 * ONE as u64);
    let [credit] = &view.credit[..] else {
        panic!("{:?}", view.credit)
    };
    assert!(!credit.reported);
    assert_eq!(amounts(credit), [19 * ONE, 17 * ONE, 2 * ONE, 0]);
    // Before the start was entered, nothing is known.
    let before = workspace
        .usage_day(&day(begun - DAY), &Zone::default(), false)
        .await
        .unwrap();
    assert_eq!((before.usage.total.requests, before.credit.len()), (1, 0));
    // The same moment belongs to another day for a clock further east.
    let east = workspace
        .usage_day(&day(begun), &Zone::fixed(60), false)
        .await
        .unwrap();
    assert_eq!(east.usage.total.requests, 2);

    for wrong in ["2026-02-30", "yesterday", ""] {
        let error = workspace
            .usage_day(wrong, &Zone::default(), false)
            .await
            .unwrap_err();
        assert_eq!(error.code, "bad_request");
    }
}
