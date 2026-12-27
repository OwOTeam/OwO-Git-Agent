//! The desks when work goes on: merges that are told once, helpers that come
//! back, and records that grow.
#![allow(clippy::unwrap_used)]

mod common;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use common::talks::{Fixture, ago, answer, fixture, result, user};
use owo_git_domain::board::Agent;
use owo_git_domain::work::desks::events::Kind;
use owo_git_domain::work::desks::needs::Wish;
use owo_git_domain::work::desks::{Doing, State, Why};
use owo_git_engine::workspace::DesksView;
use serde_json::{Value, json};

const TASK: &str =
    "Write the list of customers into a file that a spreadsheet can read, with a test for it.";
const PART: &str =
    "Show the customers in pages of fifty, and keep the page when somebody comes back to it.";

fn says(at: i64, id: &str, text: &str) -> Value {
    let mut event = answer(at, id, "", Value::Null);
    event["message"]["content"][0]["text"] = json!(text);
    event
}

/// Starts another conversation with a task.
fn starts(at: i64, name: &str, task: &str) -> [Value; 2] {
    let input = json!({ "title": name, "prompt": task });
    [
        answer(at, name, "mcp__ccd_session__start_session", input),
        result(at, name, &format!("Started local_{name}.")),
    ]
}

/// A commit as an agent makes it, with the answer of Git.
fn commits(at: i64, branch: &str, commit: &str) -> [Value; 2] {
    let input = json!({ "command": "git commit -m x", "description": "Save it" });
    let told = format!("[{branch} {}] feat: x", &commit[..7]);
    [answer(at, commit, "Bash", input), result(at, commit, &told)]
}

fn told(task: &str) -> Value {
    json!(format!("From another session:\n\n{task}"))
}

async fn desks(it: &Fixture) -> DesksView {
    it.workspace.desks(&it.id, &ago(300)).await.unwrap()
}

fn last(view: &DesksView, id: &str) -> (State, Doing) {
    let desk = view.desks.iter().find(|desk| desk.id == id).unwrap();
    let last = desk.spells.last().unwrap();
    (last.state, last.doing.clone())
}

fn merged(view: &DesksView) -> Vec<(&str, &str)> {
    let events = view.events.iter();
    let merged = events.filter(|event| event.kind == Kind::Merged);
    merged
        .map(|event| (&event.from[..], event.to.as_deref().unwrap()))
        .collect()
}

/// A work tree of the project on a new branch.
fn tree(it: &Fixture, branch: &str) -> PathBuf {
    let folder = it.home.path().join("trees").join(branch);
    let path = folder.to_str().unwrap();
    it.repo.git(&["worktree", "add", "-q", "-b", branch, path]);
    folder
}

fn commit_in(it: &Fixture, folder: &Path, file: &str, text: &str) -> String {
    std::fs::write(folder.join(file), text).unwrap();
    let folder = folder.to_str().unwrap();
    it.repo.git(&["-C", folder, "add", "."]);
    it.repo
        .git(&["-C", folder, "commit", "-q", "-m", "feat: x"]);
    it.repo.git(&["-C", folder, "rev-parse", "HEAD"])
}

fn merge_in(it: &Fixture, folder: &Path, branch: &str) {
    let folder = folder.to_str().unwrap();
    let args = ["-C", folder, "merge", "-q", "--no-ff", "-m", "m", branch];
    it.repo.git(&args);
}

/// One that leads, and `dev`, who made `commit` on a branch of its own.
fn pair(it: &Fixture, commit: &str) {
    let mut lead = vec![user(90, json!("Bring the customers to 2.0"))];
    lead.extend(starts(88, "dev", TASK));
    it.claude("lead", "[WIP-PM] Customers", &lead);
    let mut dev = vec![user(88, told(TASK))];
    dev.extend(commits(70, "a", commit));
    it.claude("dev", "Export", &dev);
}

#[tokio::test]
async fn a_merge_is_told_once() {
    let it = fixture().await;
    it.repo.write("a", "1");
    it.repo.commit("feat: start");
    let (next, a, b) = (tree(&it, "next"), tree(&it, "a"), tree(&it, "b"));
    let made = commit_in(&it, &a, "dev", "x");
    pair(&it, &made);
    // Somebody else, who works for nobody.
    let own = commit_in(&it, &b, "other", "x");
    let mut other = vec![user(60, json!("Another thing"))];
    other.extend(commits(50, "b", &own));
    let merge = json!({ "command": "git merge a", "description": "Catch up" });
    other.push(answer(1, "catch", "Bash", merge));
    other.push(result(-1, "catch", "ok"));
    it.claude("other", "Another thing", &other);

    // Only catches up, even before the others.
    merge_in(&it, &b, "a");
    assert_eq!(merged(&desks(&it).await), []);
    merge_in(&it, &next, "a");
    assert_eq!(merged(&desks(&it).await), [("dev", "lead")]);
    merge_in(&it, &b, "next");
    it.repo.git(&["merge", "-q", "--ff-only", "next"]);
    assert_eq!(merged(&desks(&it).await), [("dev", "lead")]);
}

#[tokio::test]
async fn a_merge_with_a_conflict_is_a_merge() {
    let it = fixture().await;
    it.repo.write("a", "1");
    it.repo.commit("feat: start");
    let a = tree(&it, "a");
    let made = commit_in(&it, &a, "a", "2");
    pair(&it, &made);
    it.repo.write("a", "3");
    it.repo.commit("feat: something else");
    assert!(!it.repo.try_git(&["merge", "a"]).0);
    it.repo.write("a", "both");
    it.repo.commit("Merge a after a conflict");
    assert_eq!(merged(&desks(&it).await), [("dev", "lead")]);
}

#[tokio::test]
async fn a_direct_commit_does_not_hide_the_merges_of_others() {
    let it = fixture().await;
    it.repo.write("a", "1");
    it.repo.commit("feat: start");
    let (next, a) = (tree(&it, "next"), tree(&it, "a"));
    let made = commit_in(&it, &a, "dev", "x");
    let direct = commit_in(&it, &next, "fix", "x");
    merge_in(&it, &next, "a");
    // Only now, because all records count from the same moment.
    pair(&it, &made);
    let mut lead = vec![user(90, json!("Bring the customers to 2.0"))];
    lead.extend(starts(88, "dev", TASK));
    lead.extend(starts(87, "fixer", PART));
    it.claude("lead", "[WIP-PM] Customers", &lead);
    let mut fixer = vec![user(87, told(PART))];
    fixer.extend(commits(60, "next", &direct));
    it.claude("fixer", "Repair", &fixer);
    assert_eq!(merged(&desks(&it).await), [("dev", "lead")]);
}

#[tokio::test]
async fn whoever_leads_waits_also_for_those_further_below() {
    let it = fixture().await;
    let mut lead = vec![user(90, json!("Bring the customers to 2.0"))];
    lead.extend(starts(88, "middle", TASK));
    lead.push(says(80, "e1", "It is on its way."));
    it.claude("lead", "[WIP-PM] Customers", &lead);
    let mut middle = vec![user(88, told(TASK))];
    middle.extend(starts(70, "below", PART));
    middle.push(says(60, "e2", "Somebody works on it."));
    it.claude("middle", "Export", &middle);
    let edit = json!({ "file_path": it.file("x.rs") });
    let below = [
        user(70, told(PART)),
        answer(1, "x1", "Edit", edit),
        result(1, "x1", "ok"),
    ];
    it.claude("below", "Paging", &below);
    for talk in ["lead", "middle", "below"] {
        it.open(talk, "idle");
    }
    let view = desks(&it).await;
    let waits = (State::Working, Doing::Watches { count: 1 });
    assert_eq!(last(&view, "middle"), waits);
    assert_eq!(last(&view, "lead"), waits);
}

#[tokio::test]
async fn a_helper_that_was_called_again_is_at_work() {
    let it = fixture().await;
    let call = json!({ "description": "Find the lists", "prompt": PART });
    let mut back = result(60, "h1", "Three files. agentId: h7");
    back["toolUseResult"] = json!({ "agentId": "h7", "status": "completed" });
    let again = json!({ "to": "h7", "message": "Look into the tests, too." });
    let lead = [
        user(90, json!("Where are the lists?")),
        answer(80, "h1", "Agent", call),
        back,
        answer(31, "m1", "SendMessage", again),
        result(31, "m1", "It goes on in the background."),
    ];
    it.claude("lead", "Lists", &lead);
    it.open("lead", "busy");
    let read = |at: i64, id: &str| answer(at, id, "Read", json!({ "file_path": "/x" }));
    let mut events = vec![
        user(80, json!(PART)),
        says(61, "z1", "Three files."),
        user(30, json!("Look into the tests, too.")),
        read(1, "z2"),
        result(1, "z2", "ok"),
    ];
    let write = |events: &[Value]| {
        let aside = |event: &Value| {
            let mut event = event.clone();
            event["isSidechain"] = json!(true);
            event
        };
        let events: Vec<Value> = events.iter().map(aside).collect();
        it.write(&it.place().join("lead/subagents/agent-h7.jsonl"), &events);
    };
    write(&events);
    assert_eq!(last(&desks(&it).await, "lead:h7").0, State::Working);
    events.push(says(0, "z3", "Nothing in the tests."));
    write(&events);
    assert_eq!(last(&desks(&it).await, "lead:h7").0, State::Done);
}

#[tokio::test]
async fn a_used_up_quota_waits_for_the_user_also_after_an_hour() {
    let it = fixture().await;
    let event = |at: i64, kind: &str, payload: Value| json!({ "timestamp": ago(at), "type": kind, "payload": payload });
    let ask = json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Sort the list" }] });
    let full =
        json!({ "type": "error", "message": "x", "codex_error_info": "usage_limit_exceeded" });
    // Without any answer it would be in the trash.
    let done = json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Sorted." }] });
    let begun = json!({ "id": "x", "cwd": it.repo.path });
    let events = [
        event(100, "session_meta", begun),
        event(100, "response_item", ask.clone()),
        event(99, "response_item", done),
        event(98, "event_msg", json!({ "type": "task_complete" })),
        event(95, "response_item", ask),
        event(90, "event_msg", full),
    ];
    let file = Path::new("codex/sessions/2026/12/25/rollout-x.jsonl");
    it.write(file, &events);
    let view = desks(&it).await;
    let what = String::new();
    assert_eq!(
        last(&view, "x"),
        (
            State::Failed,
            Doing::Broke {
                why: Why::Limit,
                what: what.clone()
            }
        )
    );
    let cause = Why::Limit;
    assert_eq!(view.needs.len(), 1);
    assert_eq!(view.needs[0].wish, Wish::Failed { cause, what });
}

/// Where a conversation is on the disk.
fn record(it: &Fixture, talk: &str) -> PathBuf {
    let file = it.place().join(format!("{talk}.jsonl"));
    it.home.path().join("agents").join(file)
}

fn append(file: &Path, events: &[Value]) {
    let mut file = OpenOptions::new().append(true).open(file).unwrap();
    for event in events {
        writeln!(file, "{event}").unwrap();
    }
}

/// What was understood is not read again. The test sees it because the
/// beginning of the file has become something else meanwhile.
#[tokio::test]
async fn a_record_is_read_on_from_where_it_was_left() {
    let it = fixture().await;
    let start = [
        user(90, json!("Sort the list")),
        answer(80, "x1", "Read", json!({ "file_path": "/x" })),
        result(80, "x1", "ok"),
        says(70, "x2", "By name or by date?"),
    ];
    it.claude("long", "Sort", &start);
    it.open("long", "idle");
    let asked = |text: &str| {
        (
            State::YourTurn,
            Doing::Asked {
                text: text.to_owned(),
            },
        )
    };
    assert_eq!(
        last(&desks(&it).await, "long"),
        asked("By name or by date?")
    );

    let file = record(&it, "long");
    let text = std::fs::read_to_string(&file).unwrap();
    let first = text.lines().nth(1).unwrap();
    assert!(first.contains("Sort the list"));
    std::fs::write(&file, text.replacen(first, &" ".repeat(first.len()), 1)).unwrap();
    append(
        &file,
        &[user(20, json!("By date")), says(10, "x3", "Up or down?")],
    );
    let view = desks(&it).await;
    assert_eq!(last(&view, "long"), asked("Up or down?"));
    assert_eq!(view.desks[0].asked.len(), 2);

    // Another file with the same name is another record.
    it.claude(
        "long",
        "Sort",
        &[user(9, json!("Something else")), says(8, "y1", "Why?")],
    );
    let view = desks(&it).await;
    assert_eq!(view.desks[0].asked.len(), 1);
    assert_eq!(last(&view, "long"), asked("Why?"));
}

#[tokio::test]
#[ignore = "takes long: it measures how much a large record costs while it grows"]
async fn how_long_a_large_record_takes() {
    let it = fixture().await;
    let mut events = vec![user(280, json!("Sort the list"))];
    let output = "x".repeat(50_000);
    for step in 0..2_000 {
        let (at, id) = (270 - step / 10, format!("t{step}"));
        events.push(answer(
            at,
            &id,
            "Bash",
            json!({ "command": "cargo test", "description": "Test" }),
        ));
        events.push(result(at, &id, &output));
    }
    it.claude("long", "Sort", &events);
    it.open("long", "busy");
    let file = record(&it, "long");
    println!("{} MB", std::fs::metadata(&file).unwrap().len() / 1_000_000);
    let start = Instant::now();
    desks(&it).await;
    println!("first: {} ms", start.elapsed().as_millis());
    for round in 0..3 {
        append(&file, &[says(0, &format!("n{round}"), "Still at it.")]);
        let start = Instant::now();
        desks(&it).await;
        let view = start.elapsed().as_millis();
        let start = Instant::now();
        let since = ago(300);
        let page = it.workspace.desk(&it.id, Agent::Claude, "long", &since);
        page.await.unwrap();
        println!(
            "one line more: {view} ms, the card: {} ms",
            start.elapsed().as_millis()
        );
    }
}
