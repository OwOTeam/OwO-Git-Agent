use std::path::Path;

use owo_git_domain::work::End;
use serde_json::json;

use super::*;

mod lines;
mod scripts;
mod versions;

fn log(events: &[(&str, &str, Value)]) -> Log {
    let mut reader = Reader {
        actor: "a".to_owned(),
        ..Reader::default()
    };
    for (at, kind, payload) in events {
        let event = json!({ "timestamp": at, "type": kind, "payload": payload });
        assert!(is_useful(&event.to_string()), "{event}");
        reader.take(&event);
    }
    reader.finish()
}

fn output(id: &str, text: &str) -> Value {
    json!({ "type": "function_call_output", "call_id": id, "output": text })
}

#[test]
fn reads_commands_patches_and_commits() {
    let run = |id: &str, command: &str| {
        let input = json!({ "cmd": command }).to_string();
        json!({ "type": "function_call", "name": "exec_command", "call_id": id, "arguments": input })
    };
    let patch = "*** Begin Patch\n*** Update File: src/a.rs\n@@\n*** Add File: b.rs\n*** End Patch";
    let log = log(&[
        (
            "1",
            "session_meta",
            json!({ "id": "a", "cwd": "/p", "git": { "branch": "main" }, "forked_from_id": "z" }),
        ),
        ("2", "response_item", run("c1", "git commit -m x")),
        (
            "3",
            "response_item",
            output(
                "c1",
                "Process exited with code 0\nOutput:\n[main 1a2b3c4] x",
            ),
        ),
        ("4", "response_item", run("c2", "make")),
        (
            "5",
            "response_item",
            output("c2", "{\"output\":\"x\",\"metadata\":{\"exit_code\":2}}"),
        ),
        (
            "6",
            "response_item",
            json!({ "type": "custom_tool_call", "name": "apply_patch", "call_id": "c3", "input": patch }),
        ),
        (
            "7",
            "response_item",
            json!({ "type": "custom_tool_call_output", "call_id": "c3", "output": "Exit code: 0" }),
        ),
    ]);
    assert_eq!(log.branch, "main");
    let parent = log.parent.unwrap();
    assert_eq!((&parent.actor[..], parent.how), ("z", How::Copy));
    let acts: Vec<_> = log.acts.iter().map(|act| (&act.id[..], act.end)).collect();
    let wanted = [
        ("c1", End::Done),
        ("c1:1a2b3c4", End::Done),
        ("c2", End::Failed),
        ("c3", End::Done),
        ("c3:0", End::Done),
    ];
    assert_eq!(acts, wanted);
    let paths = log.acts.iter().filter_map(|act| match &act.what {
        What::Edited { path, .. } => Some(Path::new(path)),
        _ => None,
    });
    let folder = Path::new("/p");
    assert_eq!(
        paths.collect::<Vec<_>>(),
        [folder.join("src/a.rs"), folder.join("b.rs")]
    );
}

#[test]
fn counts_every_answer_once() {
    let usage = |input: u64, cached: u64, output: u64| json!({ "input_tokens": input, "cached_input_tokens": cached, "output_tokens": output });
    let told = |total: Value, last: Value| json!({ "type": "token_count", "info": { "total_token_usage": total, "last_token_usage": last } });
    let first = told(usage(10, 4, 1), usage(10, 4, 1));
    let log = log(&[
        ("1", "turn_context", json!({ "model": "gpt-6.2-sol" })),
        ("2", "event_msg", first.clone()),
        ("3", "event_msg", first),
        ("4", "event_msg", told(usage(30, 20, 3), usage(20, 16, 2))),
        (
            "5",
            "event_msg",
            json!({ "type": "token_count", "info": null }),
        ),
    ]);
    let spent = log.acts.iter().filter_map(|act| act.spent);
    let numbers: Vec<_> = spent
        .map(|spent| (spent.input, spent.cache_read, spent.output))
        .collect();
    assert_eq!(numbers, [(6, 4, 1), (4, 16, 2)]);
}

#[test]
fn only_a_known_speed_has_a_price() {
    let told = |total: u64| {
        let used = json!({ "input_tokens": 0, "output_tokens": total });
        let info = json!({ "total_token_usage": used, "last_token_usage": { "output_tokens": 1 } });
        json!({ "type": "token_count", "info": info })
    };
    let speed = |speed: &str| {
        json!({ "type": "thread_settings_applied", "thread_id": "a",
            "thread_settings": { "service_tier": speed } })
    };
    let log = log(&[
        ("1", "session_meta", json!({ "id": "a", "cwd": "/p" })),
        ("2", "event_msg", told(1)),
        ("3", "event_msg", speed("default")),
        ("4", "event_msg", told(2)),
        ("5", "event_msg", speed("priority")),
        ("6", "event_msg", told(3)),
    ]);
    let spent = log.acts.iter().filter_map(|act| act.spent);
    let unpriced: Vec<bool> = spent.map(|spent| spent.unpriced).collect();
    assert_eq!(unpriced, [true, false, true]);
}
