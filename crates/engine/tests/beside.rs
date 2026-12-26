//! What goes on beside a conversation: commands in the background, and helpers.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::talks::{ago, answer, begin, find, fixture, notice, result, user};
use owo_git_domain::board::Agent;
use owo_git_domain::work::End;
use owo_git_domain::work::apart::Tally;
use owo_git_domain::work::category::Category;
use serde_json::{Value, json};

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

/// Its newer versions call their tools from a script, and write down whatever is
/// over. Older ones only have the script.
#[tokio::test]
async fn lists_what_codex_left_running() {
    let it = fixture().await;
    let event = |at: i64, kind: &str, payload: Value| json!({ "timestamp": ago(at), "type": kind, "payload": payload });
    let meta = |id: &str, version: &str| {
        let meta = json!({ "id": id, "cwd": it.repo.path, "cli_version": version, "history_mode": "paginated" });
        event(40, "session_meta", meta)
    };
    let ask = json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Test it" }] });
    let ask = event(40, "response_item", ask);
    let script = |at: i64, id: &str, source: &str| {
        let call =
            json!({ "type": "custom_tool_call", "name": "exec", "call_id": id, "input": source });
        event(at, "response_item", call)
    };
    let runs = |at: i64, id: &str, command: &str| {
        script(
            at,
            id,
            &format!("await tools.exec_command({{\"cmd\":\"{command}\"}});"),
        )
    };
    let answers = |at: i64, id: &str| {
        let output = json!([{ "type": "input_text", "text": "Script completed\nWall time 10.0 seconds\nOutput:\n" }]);
        let answer = json!({ "type": "custom_tool_call_output", "call_id": id, "output": output });
        event(at, "response_item", answer)
    };
    let over = |from: i64, to: i64, item: Value| {
        let time = |at: i64| owo_git_domain::time::seconds(&ago(at)).unwrap() * 1000;
        let (from, end) = (time(from), time(to));
        let over = json!({ "type": "item_completed", "started_at_ms": from, "completed_at_ms": end, "item": item });
        event(to, "event_msg", over)
    };
    let test = json!({
        "type": "CommandExecution", "id": "exec-1", "process_id": "6", "status": "failed", "exit_code": 101,
        "command": ["/bin/bash", "-lc", "API_TOKEN=tomato-soup cargo test"],
    });
    let file = it.repo.path.join("src/a.rs");
    let change = json!({
        "type": "FileChange", "id": "exec-3", "status": "completed",
        "changes": { file.to_string_lossy(): { "type": "add", "content": "" } },
    });
    let running = json!({ "command_sessions": { "sessions": { "7": { "status": "Running" } } } });
    it.write(
        Path::new("codex/sessions/2026/12/25/rollout-x.jsonl"),
        &[
            meta("x", "0.180.0"),
            ask.clone(),
            runs(30, "c1", "API_TOKEN=tomato-soup cargo test"),
            answers(29, "c1"),
            over(30, 20, test),
            runs(11, "c2", "npm run dev"),
            answers(10, "c2"),
            event(
                10,
                "world_state",
                json!({ "full": false, "state": running }),
            ),
            script(8, "c3", "await tools.apply_patch(patch);"),
            over(8, 8, change),
            answers(8, "c3"),
        ],
    );
    it.write(
        Path::new("codex/sessions/2026/12/25/rollout-y.jsonl"),
        &[
            meta("y", "0.155.0"),
            ask,
            // With the same id, one of them would be a copy.
            runs(30, "y1", "cargo test"),
            answers(29, "y1"),
        ],
    );

    let work = it.work().await;
    let beside = find(&work, "x").beside;
    assert_eq!((beside.running, beside.failed), (1, 1));
    let files = find(&work, "x").totals.files.iter();
    assert_eq!(files.collect::<Vec<_>>(), ["src/a.rs"]);
    let read = |talk: &'static str| it.workspace.work_of(&it.id, Agent::Codex, talk, None, 100);
    let page = read("x").await.unwrap();
    let jobs = page.jobs.iter();
    let jobs: Vec<_> = jobs
        .map(|job| (job.category, job.end, job.seconds))
        .collect();
    let wanted = [
        (Category::Service, End::Running, None),
        (Category::Test, End::Failed, Some(600)),
    ];
    assert_eq!(jobs, wanted);
    assert!(!page.jobs_unsaid);
    assert!(!serde_json::to_string(&page).unwrap().contains("tomato"));
    let page = read("y").await.unwrap();
    assert!(page.jobs.is_empty() && page.jobs_unsaid);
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
