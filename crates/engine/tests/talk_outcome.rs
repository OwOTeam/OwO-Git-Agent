//! How the last turn of each conversation came out, in the list and at the
//! desks. The conversations are invented.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::talks::{Fixture, ago, answer, begin, find, fixture, ids, result, user};
use owo_git_domain::work::desks::needs::Wish;
use owo_git_domain::work::desks::outcome::Outcome;
use owo_git_domain::work::desks::{Doing, State, Why};
use owo_git_engine::workspace::{Lately, WorkView};
use serde_json::{Value, json};

/// Three days ago, in minutes.
const LONG_AGO: i64 = 3 * 24 * 60;
const PART: &str =
    "Show the customers in pages of fifty, and keep the page when somebody comes back to it.";

/// Words that end a turn.
fn says(at: i64, id: &str, text: &str) -> Value {
    let mut event = answer(at, id, "", Value::Null);
    event["message"]["content"][0]["text"] = json!(text);
    event
}

/// A list of three steps.
fn steps(at: i64, id: &str, done: usize) -> [Value; 2] {
    let step = |at: usize| {
        let status = if at < done { "completed" } else { "pending" };
        json!({ "content": format!("Step {at}"), "status": status })
    };
    let todos: Vec<Value> = (0..3).map(step).collect();
    let list = json!({ "todos": todos });
    [answer(at, id, "TodoWrite", list), result(at, id, "ok")]
}

fn refused(at: i64) -> Value {
    json!({ "parentUuid": null, "type": "assistant", "timestamp": ago(at), "isApiErrorMessage": true,
        "error": "rate_limit", "message": { "model": "<synthetic>",
        "content": [{ "type": "text", "text": "No answer this time" }] } })
}

fn asks(at: i64, id: &str, question: &str) -> Value {
    let options = json!([{ "label": "Yes", "description": "Do it" }, { "label": "No", "description": "Leave it" }]);
    let question =
        json!({ "question": question, "header": "Size", "multiSelect": false, "options": options });
    answer(
        at,
        id,
        "AskUserQuestion",
        json!({ "questions": [question] }),
    )
}

impl Fixture {
    /// One that is open and rests.
    fn rests(&self, talk: &str, title: &str, events: &[Value]) {
        self.claude(talk, title, events);
        self.open(talk, "idle");
    }

    /// The list says of everybody what the desks say.
    async fn both_agree(&self) -> WorkView {
        let work = self.work().await;
        let since = ago(7 * 24 * 60);
        let view = self.workspace.desks(&self.id, &since).await.unwrap();
        let desks = view.desks;
        assert_eq!(desks.len(), work.actors.len());
        for desk in &desks {
            let last = desk.spells.last().unwrap();
            let shown = find(&work, &desk.id).outcome.as_ref();
            if matches!(
                last.doing,
                Doing::Asks { .. } | Doing::Asked { .. } | Doing::ShowsPlan
            ) {
                let questions = view.needs.iter().filter(|need| {
                    need.who == desk.id
                        && need.to.is_none()
                        && matches!(need.wish, Wish::Question { .. } | Wish::Plan)
                });
                let waits = shown.is_some_and(|outcome| outcome.waits);
                assert_eq!(questions.count(), usize::from(waits), "{}", desk.id);
            }
            let wanted = match last.state {
                State::Working | State::InLine => None,
                state => Some((state, &last.doing)),
            };
            let shown = shown.map(|came| (came.state, &came.doing));
            assert_eq!(shown, wanted, "{}", desk.id);
        }
        work
    }
}

fn came(work: &WorkView, talk: &str) -> (Doing, bool) {
    let Outcome { doing, waits, .. } = find(work, talk).outcome.clone().unwrap();
    (doing, waits)
}

#[tokio::test]
async fn each_conversation_says_how_its_last_turn_came_out() {
    let it = fixture().await;
    // At another time each: with the same ones, they would be copies of one.
    let ask = |at: i64| user(at, json!("Print the list"));
    it.rests("done", "Print", &[ask(100), says(99, "a1", "Printed.")]);
    let words = says(109, "b1", "Two sizes fit.\nA4 or A5?");
    it.rests("asked", "Print", &[ask(110), words]);
    let question = asks(119, "c1", "Shall I print both sides?");
    it.rests("asks", "Print", &[ask(120), question]);
    let [plan, listed] = steps(129, "d1", 1);
    let words = says(128, "d2", "One step is done.");
    it.rests("left", "Print", &[ask(130), plan, listed, words]);
    it.rests(
        "wip",
        "[WIP] Print",
        &[ask(140), says(139, "e1", "Printed.")],
    );
    // Without any answer, both of them would be in the trash.
    let before = |at: i64, id: &str| [ask(at), says(at - 1, id, "Printed.")];
    let stop = user(149, json!("[Request interrupted by user]"));
    let stopped = [&before(156, "f1")[..], &[ask(150), stop]].concat();
    it.rests("stopped", "Print", &stopped);
    let limit = [&before(166, "j1")[..], &[ask(160), refused(159)]].concat();
    it.rests("limit", "Print", &limit);
    // It was closed in the middle of a step.
    let [plan, listed] = steps(169, "g1", 1);
    it.claude("cut", "Print", &[ask(170), plan, listed]);
    let [plan, listed] = steps(179, "h1", 1);
    let words = says(178, "h2", "Enough for today.");
    it.rests("marked", "[done] Print", &[ask(180), plan, listed, words]);
    let mut runs = vec![ask(190)];
    runs.extend(begin(20, "i1", "npm test", "All tests"));
    runs.push(says(19, "i2", "The tests run."));
    it.rests("runs", "Print", &runs);

    let work = it.both_agree().await;
    let (why, what) = (Why::Limit, String::new());
    let (size, sides) = (
        "A4 or A5?".to_owned(),
        "Shall I print both sides?".to_owned(),
    );
    for (talk, doing, waits) in [
        ("done", Doing::Finished, false),
        ("asked", Doing::Asked { text: size }, true),
        ("asks", Doing::Asks { text: sides }, true),
        ("left", Doing::Left { steps: 2 }, true),
        ("wip", Doing::Unfinished, true),
        ("stopped", Doing::Stopped, false),
        ("limit", Doing::Broke { why, what }, false),
        ("cut", Doing::CutOff, false),
        ("marked", Doing::Finished, false),
    ] {
        assert_eq!(came(&work, talk), (doing, waits), "{talk}");
        // The details say the same as the list.
        assert_eq!(it.of(talk).await.actor, *find(&work, talk), "{talk}");
    }
    assert_eq!(find(&work, "runs").outcome, None);
    // A step that is left is not one that it is at.
    assert_eq!(find(&work, "left").doing, None);
}

#[tokio::test]
async fn what_is_closed_or_old_keeps_its_words_and_waits_for_nobody() {
    let it = fixture().await;
    let events = |at: i64, id: &str| [user(at, json!("Print the list")), says(at - 1, id, "A4?")];
    it.rests("open", "Print", &events(30, "a"));
    it.claude("closed", "Print", &events(40, "b"));
    it.rests("old", "Print", &events(LONG_AGO, "c"));
    let work = it.both_agree().await;
    let asked = Doing::Asked {
        text: "A4?".to_owned(),
    };
    for (talk, waits) in [("open", true), ("closed", false), ("old", false)] {
        assert_eq!(came(&work, talk), (asked.clone(), waits), "{talk}");
    }
}

#[tokio::test]
async fn codex_says_as_much_as_its_record_does() {
    let it = fixture().await;
    let event = |at: i64, kind: &str, payload: Value| json!({ "timestamp": ago(at), "type": kind, "payload": payload });
    let message = |at: i64, role: &str, text: &str| {
        let content = json!([{ "type": "input_text", "text": text }]);
        let payload = json!({ "type": "message", "role": role, "content": content });
        event(at, "response_item", payload)
    };
    for (id, at, words) in [("sorted", 200, "Sorted."), ("size", 300, "Up or down?")] {
        let meta = json!({ "id": id, "cwd": it.repo.path });
        let lines = [
            event(at, "session_meta", meta),
            message(at, "user", "Sort the list"),
            message(at - 9, "assistant", words),
            event(at - 10, "event_msg", json!({ "type": "task_complete" })),
        ];
        let file = format!("codex/sessions/2026/12/25/rollout-{id}.jsonl");
        it.write(Path::new(&file), &lines);
    }
    let question = json!({ "id": "order", "header": "Order", "question": "By name or by date?", "options": [] });
    let call = json!({
        "type": "function_call", "name": "request_user_input", "namespace": "message_user",
        "call_id": "q1", "arguments": json!({ "questions": [question] }).to_string(),
    });
    let lines = [
        event(
            100,
            "session_meta",
            json!({ "id": "tool", "cwd": it.repo.path }),
        ),
        message(100, "user", "Sort the list"),
        event(90, "response_item", call),
    ];
    let file = Path::new("codex/sessions/2026/12/25/rollout-tool.jsonl");
    it.write(file, &lines);

    let work = it.both_agree().await;
    assert_eq!(came(&work, "sorted"), (Doing::Finished, false));
    // It does not write down that it was closed, so the question still stands.
    let text = "Up or down?".to_owned();
    assert_eq!(came(&work, "size"), (Doing::Asked { text }, true));
    // It has a tool of its own for this, and waits for the answer.
    let text = "By name or by date?".to_owned();
    assert_eq!(came(&work, "tool"), (Doing::Asks { text }, true));
}

/// Codex says that it is done with its turn, and a command of it still runs.
#[tokio::test]
async fn codex_is_at_work_as_long_as_its_command_runs() {
    let it = fixture().await;
    let event = |at: i64, kind: &str, payload: Value| json!({ "timestamp": ago(at), "type": kind, "payload": payload });
    let message = |at: i64, role: &str, text: &str| {
        let content = json!([{ "type": "input_text", "text": text }]);
        let payload = json!({ "type": "message", "role": role, "content": content });
        event(at, "response_item", payload)
    };
    let lines = |id: &str, at: i64| {
        let call = format!("{id}1");
        let arguments = json!({ "cmd": "cargo test" }).to_string();
        let runs = json!({ "type": "function_call", "name": "exec_command", "call_id": call, "arguments": arguments });
        let said = "Chunk ID: 1f\nWall time: 10.0000 seconds\nProcess running with session ID 7\nOutput:\n";
        let answer = json!({ "type": "function_call_output", "call_id": call, "output": said });
        vec![
            event(at, "session_meta", json!({ "id": id, "cwd": it.repo.path })),
            message(at, "user", "Test the list"),
            event(at - 1, "response_item", runs),
            event(at - 2, "response_item", answer),
            message(at - 3, "assistant", &format!("The tests of {id} run.")),
            event(at - 3, "event_msg", json!({ "type": "task_complete" })),
        ]
    };
    let millis = |at: i64| owo_git_domain::time::seconds(&ago(at)).unwrap() * 1000;
    let over = json!({
        "type": "CommandExecution", "id": "ended1", "process_id": "7", "status": "completed",
        "command": ["/bin/bash", "-lc", "cargo test"], "exit_code": 0,
    });
    let over = json!({ "type": "item_completed", "item": over, "started_at_ms": millis(139), "completed_at_ms": millis(20) });
    let mut ended = lines("ended", 140);
    ended.push(event(20, "event_msg", over));
    for (id, lines) in [
        ("runs", lines("runs", 40)),
        ("lost", lines("lost", 100)),
        ("ended", ended),
    ] {
        let file = format!("codex/sessions/2026/12/25/rollout-{id}.jsonl");
        it.write(Path::new(&file), &lines);
    }

    let work = it.both_agree().await;
    let beside = |talk: &str| find(&work, talk).beside;
    assert_eq!(find(&work, "runs").outcome, None);
    assert_eq!(beside("runs").running, 1);
    // An hour without a word, and nobody can say whether it goes on.
    assert_eq!(came(&work, "lost"), (Doing::Finished, false));
    assert_eq!((beside("lost").running, beside("lost").unclear), (0, 1));
    assert_eq!(came(&work, "ended"), (Doing::Finished, false));
    assert_eq!(beside("ended").done, 1);
}

#[tokio::test]
async fn whoever_waits_for_one_in_the_archive_is_at_work() {
    let it = fixture().await;
    let start = json!({ "title": "Paging", "prompt": PART });
    let lead = [
        user(90, json!("Bring the customers to 2.0")),
        answer(88, "s1", "mcp__ccd_session__start_session", start),
        result(88, "s1", "Started local_child."),
        says(80, "e1", "It is on its way."),
    ];
    it.rests("lead", "Customers", &lead);
    let edit = json!({ "file_path": it.file("page.rs") });
    let child = [
        user(87, json!(format!("From another session:\n\n{PART}"))),
        answer(1, "x1", "Edit", edit),
    ];
    it.claude("child", "Paging", &child);
    it.open("child", "busy");
    assert_eq!(find(&it.both_agree().await, "lead").outcome, None);

    let talks = ids(&["child"]);
    let list = it.workspace.archive_talks(&it.id, &talks, true);
    list.await.unwrap();
    for lately in [Lately::Week, Lately::All] {
        let work = it.workspace.work(&it.id, lately).await.unwrap();
        assert_eq!((work.actors.len(), work.archived), (1, 1));
        assert_eq!(find(&work, "lead").outcome, None);
    }
}
