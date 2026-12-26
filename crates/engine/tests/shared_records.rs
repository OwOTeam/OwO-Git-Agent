//! What the desks, the lists and the lamps work out from the same records: on
//! one thread, from acts that everybody shares, and again after they were
//! forgotten. Always the same answers. The conversations are invented.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use common::talks::{Fixture, ago, answer, begin, fixture, place_of, result, turn, user};
use owo_git_domain::board::Agent;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Lately, Workspace};
use serde_json::json;

const DAY: Duration = Duration::from_secs(86_400);

const LOOK: &str = "Look for every place where the list of customers is printed.";

/// One with a commit and a helper, and a fork of it that runs a command. No
/// time in here is near one at which something counts as over.
async fn busy() -> Fixture {
    let it = fixture().await;
    it.repo.write("a.rs", "x");
    it.repo.commit("feat: sort");
    let short = &it.repo.head()[..7];
    let edit = json!({ "file_path": it.file("src/a.rs") });
    let commit = json!({ "command": "git commit -m x", "description": "Save it" });
    let sent = json!({ "description": "Look around", "prompt": LOOK });
    let first = [
        user(47, json!("Sort the list")),
        answer(46, "t1", "Edit", edit.clone()),
        result(46, "t1", "ok"),
        answer(44, "t2", "Bash", commit),
        result(44, "t2", &format!("[main {short}] feat: sort")),
        answer(43, "t3", "Agent", sent),
        result(41, "t3", "Three files."),
    ];
    let shared = turn(38, "Print it, too");
    let old = [&first[..], &shared, &turn(34, "Now the pages")].concat();
    it.claude("a", "[WIP-PM] Sorting", &old);
    let mut helper = [
        user(43, json!(LOOK)),
        answer(42, "h1", "Edit", edit),
        result(42, "h1", "ok"),
    ];
    for event in &mut helper {
        event["isSidechain"] = json!(true);
    }
    it.write(&it.place().join("a/subagents/agent-h7.jsonl"), &helper);
    let runs = begin(28, "t5", "cargo test", "Try all");
    let own = [&turn(32, "Another way")[..], &runs].concat();
    it.claude("b", "Printing", &[&shared[..], &own].concat());
    it.open("b", "busy");
    it
}

/// Everything that can be asked, as it goes to the page.
async fn answers(it: &Fixture, workspace: &Arc<Workspace>, since: &str) -> Vec<String> {
    let (id, week) = (&it.id, Lately::Week);
    let mut all = Vec::new();
    let desks = workspace.desks(id, since).await.unwrap();
    all.push(serde_json::to_string(&desks).unwrap());
    let work = workspace.work(id, week).await.unwrap();
    all.push(serde_json::to_string(&work).unwrap());
    // Whatever still goes on ends there with the present second.
    let rows = workspace.timeline(id, week).await.unwrap().rows;
    let rows = rows
        .iter()
        .map(|one| (&one.title, one.going, &one.row.busy));
    all.push(format!("{:?}", rows.collect::<Vec<_>>()));
    for actor in ["a", "a:h7", "b"] {
        let page = workspace.work_of(id, Agent::Claude, actor, None, 100);
        all.push(serde_json::to_string(&page.await.unwrap()).unwrap());
        let desk = workspace.desk(id, Agent::Claude, actor, since);
        all.push(serde_json::to_string(&desk.await.unwrap()).unwrap());
    }
    let lamps = workspace.lamps().await.unwrap();
    all.push(serde_json::to_string(&lamps).unwrap());
    all
}

#[tokio::test]
async fn what_was_forgotten_is_read_again() {
    let it = busy().await;
    let since = ago(300);
    let first = answers(&it, &it.workspace, &since).await;
    // Asked again, and by a program that has read nothing yet.
    assert_eq!(answers(&it, &it.workspace, &since).await, first);
    let fresh = Workspace::open(Home::isolated_in(it.home.path())).unwrap();
    assert_eq!(answers(&it, &Arc::new(fresh), &since).await, first);

    // Two conversations and a helper. Nobody has left them alone for a day.
    assert_eq!(it.workspace.forget_unused(DAY), 0);
    assert_eq!(it.workspace.forget_unused(Duration::ZERO), 3);
    assert_eq!(it.workspace.forget_unused(Duration::ZERO), 0);
    assert_eq!(answers(&it, &it.workspace, &since).await, first);
}

#[tokio::test]
async fn a_conversation_that_went_on_meanwhile_is_whole_again() {
    let it = fixture().await;
    let begins = turn(9, "Sort the list");
    it.claude("a", "Sorting", &begins);
    assert_eq!(it.of("a").await.total, 2);
    it.workspace.forget_unused(Duration::ZERO);
    let more = turn(5, "And print it");
    it.claude("a", "Sorting", &[&begins[..], &more].concat());
    let page = it.of("a").await;
    assert_eq!((page.total, &page.goal[..]), (4, "Sort the list"));
}

#[tokio::test]
async fn several_who_ask_at_once_get_what_each_would_get_alone() {
    let it = busy().await;
    let other = TestRepo::new();
    let id = it.workspace.add(&other.path).await.unwrap().id;
    let mut events = turn(7, "Draw a map");
    events[0]["cwd"] = json!(other.path);
    events.insert(0, json!({ "type": "custom-title", "customTitle": "Map" }));
    it.write(&place_of(&other.path).join("x.jsonl"), &events);

    let since = ago(300);
    let alone = answers(&it, &it.workspace, &since).await;
    let theirs = it.workspace.desks(&id, &since).await.unwrap();
    assert_eq!(theirs.desks.len(), 1);
    it.workspace.forget_unused(Duration::ZERO);
    let (one, two, again) = tokio::join!(
        answers(&it, &it.workspace, &since),
        answers(&it, &it.workspace, &since),
        it.workspace.desks(&id, &since),
    );
    assert_eq!((one, two), (alone.clone(), alone));
    assert_eq!(again.unwrap(), theirs);
}

#[tokio::test]
async fn whoever_leaves_early_takes_nobody_along() {
    let it = busy().await;
    let since = ago(300);
    for wait in [0, 1, 5, 20] {
        // The window was closed in the middle of it.
        let asked = it.workspace.desks(&it.id, &since);
        let _ = tokio::time::timeout(Duration::from_millis(wait), asked).await;
    }
    assert_eq!(
        it.workspace
            .desks(&it.id, &since)
            .await
            .unwrap()
            .desks
            .len(),
        3
    );
}

#[tokio::test]
async fn an_error_is_said_as_before() {
    let it = busy().await;
    let page = it
        .workspace
        .work_of(&it.id, Agent::Claude, "none", None, 10);
    assert_eq!(page.await.unwrap_err().code, "unknown_talk");
    let desks = it.workspace.desks("none", &ago(300)).await;
    assert_eq!(desks.unwrap_err().code, "unknown_project");
    let wrong = it.workspace.desks(&it.id, "yesterday").await;
    assert_eq!(wrong.unwrap_err().code, "bad_request");
}

/// Other programs read this, too, so how it is kept in here must not show.
#[tokio::test]
async fn an_act_is_written_as_before() {
    let it = fixture().await;
    let (from, input) = (
        ago(4),
        json!({ "command": "cargo test", "description": "Try all" }),
    );
    let mut runs = answer(4, "t", "Bash", input);
    runs["timestamp"] = json!(from);
    it.claude("a", "Sorting", &[user(5, json!("Do it")), runs]);
    it.open("a", "busy");
    let page = serde_json::to_value(it.of("a").await).unwrap();
    let acts = page["acts"].as_array().unwrap();
    let act = acts.iter().find(|act| act["id"] == "t").unwrap();
    let expected = format!(
        r#"{{"id":"t","actor":"a","from":"{from}","to":null,"kind":"ran","note":"Try all","background":false,"category":"test","waits":false,"end":"running","spent":null}}"#
    );
    assert_eq!(act.to_string(), expected);
}
