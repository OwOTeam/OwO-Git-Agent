//! What goes on beside a conversation: commands in the background, and helpers.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{ago, answer, find, fixture, result, user};
use owo_git_domain::board::Agent;
use owo_git_domain::work::End;
use owo_git_domain::work::apart::Tally;
use owo_git_domain::work::category::Category;
use serde_json::{Value, json};

/// A command in the background, from its call to the answer that it runs.
fn begin(at: i64, id: &str, command: &str, note: &str) -> [Value; 2] {
    let input = json!({ "command": command, "description": note, "run_in_background": true });
    let mut runs = result(at, id, "It runs in the background.");
    runs["toolUseResult"] = json!({ "backgroundTaskId": format!("task-{id}") });
    [answer(at, id, "Bash", input), runs]
}

fn notice(at: i64, id: &str, status: &str) -> Value {
    let text = format!(
        "<task-notification>\n<task-id>task-{id}</task-id>\n<status>{status}</status>\n</task-notification>"
    );
    json!({ "type": "queue-operation", "timestamp": ago(at), "content": text })
}

#[tokio::test]
async fn lists_what_runs_in_the_background() {
    let it = fixture().await;
    let test = "API_TOKEN=tomato-soup flock /tmp/a.lock cargo test";
    let mut events = vec![user(40, json!("Test it"))];
    events.extend(begin(30, "t1", test, "Test the engine"));
    events.extend(begin(26, "t2", "npm test", ""));
    events.push(notice(20, "t1", "failed"));
    events.push(notice(16, "t2", "completed"));
    events.extend(begin(10, "t3", "npm run dev", "Show the page"));
    events.extend(begin(9, "t4", "sleep 600", ""));
    events.push(answer(8, "t5", "TaskStop", json!({ "task_id": "task-t4" })));
    events.push(result(8, "t5", "Stopped"));
    // The conversation waits for this one, so it is not beside it.
    let build = json!({ "command": "cargo build", "description": "Build" });
    events.push(answer(7, "t6", "Bash", build));
    events.push(result(6, "t6", "Built"));
    it.claude("a", "Test", &events);
    it.open("a", "idle");

    let work = it.work().await;
    let expected = Tally {
        running: 1,
        done: 1,
        failed: 1,
        stopped: 1,
        unclear: 0,
    };
    assert_eq!(find(&work, "a").beside, expected);

    let page = it.of("a").await;
    let jobs: Vec<_> = page
        .jobs
        .iter()
        .map(|job| (&job.id[..], job.category, job.end, job.seconds))
        .collect();
    let wanted = [
        ("t3", Category::Service, End::Running, None),
        ("t4", Category::Wait, End::Stopped, Some(60)),
        ("t2", Category::Test, End::Done, Some(600)),
        ("t1", Category::Test, End::Failed, Some(600)),
    ];
    assert_eq!(jobs, wanted);
    // Six of these minutes were the same for both.
    let took = &page.took[0];
    assert_eq!((took.category, took.waits), (Category::Test, true));
    assert_eq!((took.seconds, took.added), (840, 1200));
    // The secret is nowhere, and only what ran beside is told as a command.
    let text = serde_json::to_string(&page).unwrap();
    assert!(!text.contains("tomato"), "{text}");
    assert!(!text.contains("cargo build"), "{text}");
    assert_eq!(
        page.jobs[3].command,
        "API_TOKEN=••• flock /tmp/a.lock cargo test"
    );

    // Closed: nobody knows what became of the service.
    std::fs::remove_file(it.home.path().join("agents/claude/sessions/a.json")).unwrap();
    let page = it.of("a").await;
    assert_eq!(page.actor.beside.unclear, 1);
    let service = page
        .took
        .iter()
        .find(|one| one.category == Category::Service);
    assert_eq!(service.map(|one| (one.seconds, one.unclear)), Some((0, 1)));
}

#[tokio::test]
async fn a_week_counts_what_two_conversations_ran_together_once() {
    let it = fixture().await;
    let tests = |begin_at: i64, end_at: i64, id: &str| {
        let mut events = begin(begin_at, id, "cargo test", "").to_vec();
        events.push(notice(end_at, id, "completed"));
        events
    };
    // The first one is older than a week.
    let mut events = vec![user(8 * 24 * 60, json!("Test it"))];
    events.extend(tests(8 * 24 * 60 - 1, 8 * 24 * 60 - 50, "t0"));
    events.extend(tests(30, 20, "t1"));
    it.claude("a", "Engine", &events);
    let mut events = vec![user(40, json!("Test it, too"))];
    events.extend(tests(26, 16, "t2"));
    it.claude("b", "Web", &events);

    let week = it.work().await.week;
    let week: Vec<_> = week.iter().map(|one| (one.category, one.count)).collect();
    assert_eq!(week, [(Category::Test, 2)]);
    let took = &it.work().await.week[0];
    assert_eq!((took.seconds, took.added), (840, 1200));
}

#[tokio::test]
async fn helpers_of_helpers_stay_with_the_one_that_sent_them() {
    let it = fixture().await;
    let call = |at, id: &str, title: &str| {
        let input = json!({ "description": title, "prompt": format!("{title} everywhere, and write down each place that you find.") });
        answer(at, id, "Agent", input)
    };
    let ended = |at, id: &str, helper: &str| {
        let mut one = result(at, id, "Found it");
        one["toolUseResult"] = json!({ "status": "completed", "agentId": helper });
        one
    };
    it.claude(
        "lead",
        "Plan",
        &[
            user(30, json!("Plan the work")),
            call(29, "t1", "Look"),
            ended(20, "t1", "h1"),
        ],
    );
    let inside = |events: &[Value]| {
        let mut events = events.to_vec();
        for event in &mut events {
            event["isSidechain"] = json!(true);
        }
        events
    };
    let folder = it.place().join("lead/subagents");
    let first = inside(&[
        user(28, json!("Look")),
        call(27, "t2", "Count"),
        ended(22, "t2", "h2"),
    ]);
    it.write(&folder.join("agent-h1.jsonl"), &first);
    let second = inside(&[user(26, json!("Count")), answer(24, "t3", "", Value::Null)]);
    it.write(&folder.join("agent-h2.jsonl"), &second);

    let work = it.work().await;
    let parent = |id: &str| find(&work, id).actor.parent.clone().unwrap().actor;
    assert_eq!(parent("lead:h1"), "lead");
    assert_eq!(parent("lead:h2"), "lead:h1");
    assert_eq!(find(&work, "lead:h2").end, Some(End::Done));
    assert_eq!(find(&work, "lead").end, None);
    assert_eq!(find(&work, "lead").beside.done, 1);

    // Its own conversation, and never one that is not there.
    let read = |talk: &'static str| {
        it.workspace
            .read_talk(&it.id, Agent::Claude, talk, None, 10)
    };
    let page = read("lead:h2").await.unwrap();
    let said: Vec<_> = page.messages.iter().map(|one| &one.text[..]).collect();
    assert_eq!(said, ["Count", "Done."]);
    assert_eq!(
        read("lead").await.unwrap().messages[0].text,
        "Plan the work"
    );
    for wrong in ["lead:h9", "lead:../h1", "other:h1"] {
        assert_eq!(read(wrong).await.unwrap_err().code, "unknown_talk");
    }
}
