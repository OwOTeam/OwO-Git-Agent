//! Invented records. Nobody's real words are in here.

use std::sync::Arc;

use owo_git_domain::work::Act;
use serde_json::json;

use super::*;

fn log(events: &[Value]) -> Log {
    let mut reader = Reader {
        actor: "a".to_owned(),
        ..Reader::default()
    };
    for event in events {
        assert!(is_useful(&event.to_string()), "{event}");
        reader.take(event);
    }
    reader.finish()
}

fn call(at: &str, id: &str, name: &str, input: Value) -> Value {
    json!({ "type": "assistant", "timestamp": at, "message": { "id": format!("m-{id}"), "model": "claude-opus-5-6",
        "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }] } })
}

fn result(at: &str, id: &str, output: &str, more: Value) -> Value {
    json!({ "type": "user", "timestamp": at, "toolUseResult": more,
        "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": output }] } })
}

fn asked(at: &str, id: &str, text: &str) -> Value {
    json!({ "type": "user", "uuid": id, "timestamp": at, "message": { "content": text } })
}

fn of<'a>(log: &'a Log, id: &str) -> &'a Act {
    log.acts.iter().find(|act| act.id == id).unwrap()
}

#[test]
fn follows_a_command_to_its_end_and_finds_its_commit() {
    let run = |id: &str, command: &str| {
        call(
            "1",
            id,
            "Bash",
            json!({ "command": command, "description": "Save" }),
        )
    };
    let mut failed = result("3", "t2", "error: x", Value::Null);
    failed["message"]["content"][0]["is_error"] = json!(true);
    let log = log(&[
        run("t1", "git commit -m x"),
        run("t2", "make"),
        run("t3", "make"),
        result("2", "t1", "[main 1a2b3c4] x\n 1 file changed", Value::Null),
        failed,
        result("4", "t3", "", json!({ "interrupted": true })),
    ]);
    let ends = ["t1", "t2", "t3"].map(|id| (of(&log, id).end, of(&log, id).to.as_deref()));
    let wanted = [(End::Done, "2"), (End::Failed, "3"), (End::Stopped, "4")];
    assert_eq!(ends, wanted.map(|(end, at)| (end, Some(at))));
    let (commit, branch) = ("1a2b3c4".to_owned(), Some("main".to_owned()));
    assert_eq!(
        of(&log, "t1:1a2b3c4").what,
        What::Committed { commit, branch }
    );
}

#[test]
fn what_runs_apart_ends_with_a_notice() {
    let apart = json!({ "description": "Wait", "run_in_background": true });
    let notice = |task: &str, status: &str| {
        format!(
            "<task-notification>\n<task-id>{task}</task-id>\n<status>{status}</status>\n</task-notification>"
        )
    };
    let events = [
        call("1", "t1", "Bash", apart.clone()),
        result("2", "t1", "Running", json!({ "backgroundTaskId": "b1" })),
        call(
            "2",
            "t2",
            "Agent",
            json!({ "description": "Look", "prompt": "x" }),
        ),
        result(
            "3",
            "t2",
            "Started",
            json!({ "status": "async_launched", "agentId": "h1" }),
        ),
        call("3", "t3", "Bash", apart),
        result("3", "t3", "Running", json!({ "backgroundTaskId": "b3" })),
        json!({ "type": "queue-operation", "timestamp": "5", "content": notice("b1", "failed") }),
        json!({ "type": "user", "timestamp": "6", "message": { "content": notice("b1", "completed") } }),
        json!({ "type": "user", "timestamp": "7", "message": { "content": notice("h1", "completed") } }),
    ];
    let log = log(&events);
    let ends = ["t1", "t2", "t3"].map(|id| (of(&log, id).end, of(&log, id).to.as_deref()));
    let wanted = [
        (End::Failed, Some("5")),
        (End::Done, Some("7")),
        (End::Running, None),
    ];
    assert_eq!(ends, wanted);
    let What::Started { whom, .. } = &of(&log, "t2").what else {
        panic!("no helper")
    };
    assert_eq!(whom.as_deref(), Some("h1"));
    // A notice is not what somebody asked for.
    assert!(
        !log.acts
            .iter()
            .any(|act| matches!(act.what, What::Asked { .. }))
    );
}

#[test]
fn a_watch_ends_when_its_time_is_over() {
    let watch = json!({ "description": "Failures", "command": "tail -f log", "timeout_ms": 60000 });
    let news = |text: &str| {
        format!(
            "<task-notification>\n<task-id>m1</task-id>\n<summary>Monitor event: \"Failures\"</summary>\n<event>{text}</event>\n</task-notification>"
        )
    };
    let begun = |persistent: bool| {
        let left = json!({ "taskId": "m1", "timeoutMs": 60000, "persistent": persistent });
        [
            call("1", "t1", "Monitor", watch.clone()),
            result("2", "t1", "Started", left),
            json!({ "type": "user", "timestamp": "3", "message": { "content": news("one failed") } }),
        ]
    };
    let still = log(&begun(false));
    assert_eq!(of(&still, "t1").end, End::Running);
    assert_eq!(still.limits.get("t1"), Some(&60));
    assert!(log(&begun(true)).limits.is_empty());

    let over = "[Monitor expired after 1m with 1 events delivered. Re-arm it if you still need the watch.]";
    let mut events = begun(false).to_vec();
    events.push(json!({ "type": "user", "timestamp": "4", "message": { "content": news(over) } }));
    let ended = log(&events);
    let watch = of(&ended, "t1");
    assert_eq!((watch.end, watch.to.as_deref()), (End::Done, Some("4")));

    // The agent does not need it any more.
    let mut events = begun(false).to_vec();
    events.push(call("4", "t2", "TaskStop", json!({ "task_id": "m1" })));
    events.push(result("5", "t2", "Stopped", json!({ "task_id": "m1" })));
    let ended = log(&events);
    let watch = of(&ended, "t1");
    assert_eq!((watch.end, watch.to.as_deref()), (End::Stopped, Some("5")));
}

#[test]
fn keeps_what_ties_conversations_together() {
    let brief = json!({ "title": "Sort", "prompt": "Sort the list" });
    let from = "<cross-session-message from=\"local_b\">\nDone\n</cross-session-message>";
    let mut other =
        json!({ "type": "user", "uuid": "u2", "timestamp": "5", "message": { "content": from } });
    other["origin"] = json!({ "kind": "peer" });
    let log = log(&[
        json!({ "type": "user", "uuid": "u1", "timestamp": "1", "gitBranch": "main", "message": { "content": "Go on" } }),
        call("2", "t1", "mcp__ccd_session__start_session", brief),
        result("3", "t1", "Started session local_b-1 (Sort).", Value::Null),
        call(
            "4",
            "t2",
            "SendMessage",
            json!({ "to": "local_b-1", "message": "And test it" }),
        ),
        other,
    ]);
    assert_eq!((&log.opening[..], &log.branch[..]), ("Go on", "main"));
    assert_eq!(log.dispatches[0].instructions, "Sort the list");
    assert_eq!(log.started["t1"], "local_b-1");
    assert_eq!(
        (&log.sent[0].other[..], &log.sent[0].text[..]),
        ("local_b-1", "And test it")
    );
    assert_eq!(
        (&log.received[0].other[..], log.received[0].text.trim()),
        ("local_b", "Done")
    );
    let by = Some("local_b".to_owned());
    assert_eq!(of(&log, "u1").what, What::Asked { by: None });
    assert_eq!(of(&log, "u2").what, What::Asked { by });
}

#[test]
fn counts_what_answers_used() {
    let usage = |kept: Value| {
        spent(
            &json!({ "input_tokens": 1, "output_tokens": 2, "cache_read_input_tokens": 3,
            "cache_creation_input_tokens": 9, "cache_creation": kept }),
        )
        .unwrap()
    };
    let kept = json!({ "ephemeral_5m_input_tokens": 4, "ephemeral_1h_input_tokens": 5 });
    let told = usage(kept);
    assert_eq!(
        (told.cache_short, told.cache_long, told.estimated),
        (4, 5, false)
    );
    // Older records do not say how long it is kept.
    let older = usage(Value::Null);
    assert_eq!(
        (older.cache_short, older.cache_long, older.estimated),
        (9, 0, true)
    );
    assert_eq!(spent(&json!({})), None);
    // Faster or cheaper than usual, and the list has no price for that.
    let unpriced = |more: Value| {
        let mut usage = json!({ "input_tokens": 1 });
        let more = more.as_object().unwrap().clone();
        usage.as_object_mut().unwrap().extend(more);
        spent(&usage).unwrap().unpriced
    };
    assert!(unpriced(json!({ "speed": "fast" })));
    assert!(unpriced(json!({ "service_tier": "batch" })));
    assert!(!unpriced(
        json!({ "speed": "standard", "service_tier": "standard" })
    ));
    assert!(!unpriced(json!({})));
}

#[test]
fn a_log_stays_as_it_is_when_its_file_goes_on() {
    let runs = |at: &str, id: &str| {
        let input = json!({ "command": "cargo test", "description": "Run the tests" });
        call(at, id, "Bash", input)
    };
    let mut reader = Reader::new("a", false);
    reader.take(&asked("2026-12-25T10:00:00Z", "u1", "Sort the list"));
    reader.take(&runs("2026-12-25T10:00:01Z", "1"));
    let first = reader.clone().finish();
    reader.take(&result("2026-12-25T10:00:05Z", "1", "ok", Value::Null));
    reader.take(&asked("2026-12-25T10:00:09Z", "u2", "And the other one"));
    let later = reader.clone().finish();

    assert_eq!(
        (of(&first, "1").end, of(&later, "1").end),
        (End::Running, End::Done)
    );
    assert_eq!((first.acts.len(), later.acts.len()), (3, 4));
    assert_eq!((first.words.acts.len(), later.words.acts.len()), (1, 2));
    assert_eq!(first.words.opening, later.words.opening);
    assert_eq!(&of(&first, "1").actor[..], "a");
    // Both have the same ones, except for the one that has ended meanwhile.
    let both = first.acts.iter().zip(&later.acts);
    let same = both.map(|(first, later)| Arc::ptr_eq(first, later));
    assert_eq!(same.collect::<Vec<_>>(), [true, true, false]);
}
