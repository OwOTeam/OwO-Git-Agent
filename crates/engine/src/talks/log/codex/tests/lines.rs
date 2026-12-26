//! Lines of invented records, in the shape that 0.180.0 writes (checked on
//! 2026-12-27).

use owo_git_domain::time::rfc3339_exact;
use owo_git_domain::work::Act;
use serde_json::json;

use super::super::*;
use super::output;

pub const NEW: &str = "0.180.0";
/// Commands are only in its scripts.
pub const OLD: &str = "0.155.0";

/// Milliseconds after the beginning.
pub fn time(at: i64) -> i64 {
    1_798_360_000_000 + at
}

pub fn event(at: i64, kind: &str, payload: Value) -> Value {
    json!({ "timestamp": rfc3339_exact(time(at)), "type": kind, "payload": payload })
}

pub fn begins(version: &str) -> Value {
    let meta =
        json!({ "id": "a", "cwd": "/p", "cli_version": version, "history_mode": "paginated" });
    event(0, "session_meta", meta)
}

pub fn script(at: i64, id: &str, source: &str) -> Value {
    let call =
        json!({ "type": "custom_tool_call", "name": "exec", "call_id": id, "input": source });
    event(at, "response_item", call)
}

pub fn runs(command: &str) -> String {
    format!("const r = await tools.exec_command({{\"cmd\":\"{command}\"}});\ntext(r.output);\n")
}

/// `state` is the first line that Codex writes, and `said` is from the script.
pub fn answers(at: i64, id: &str, state: &str, said: &str) -> Value {
    let text = |text: &str| json!({ "type": "input_text", "text": text });
    let head = format!("{state}\nWall time 0.1 seconds\nOutput:\n");
    let output = json!([text(&head), text(said)]);
    let kind = "custom_tool_call_output";
    let answer = json!({ "type": kind, "call_id": id, "output": output });
    event(at, "response_item", answer)
}

pub fn calls(at: i64, id: &str, name: &str, arguments: Value) -> Value {
    let arguments = arguments.to_string();
    let call =
        json!({ "type": "function_call", "name": name, "call_id": id, "arguments": arguments });
    event(at, "response_item", call)
}

pub fn told(at: i64, id: &str, state: &str, said: &str) -> Value {
    let text = format!("Chunk ID: 1f\nWall time: 1.0000 seconds\n{state}\nOutput:\n{said}");
    event(at, "response_item", output(id, &text))
}

pub fn over(from: i64, to: i64, item: Value) -> Value {
    let (from, to) = (time(from), time(to));
    let payload = json!({ "type": "item_completed", "started_at_ms": from, "completed_at_ms": to, "item": item });
    json!({ "timestamp": rfc3339_exact(to + 2), "type": "event_msg", "payload": payload })
}

pub fn ran(from: i64, to: i64, id: &str, command: &str, session: &str, code: i64) -> Value {
    let status = if code == 0 { "completed" } else { "failed" };
    let item = json!({
        "type": "CommandExecution", "id": id, "process_id": session, "status": status,
        "command": ["/bin/bash", "-lc", command], "cwd": "file:///p", "source": "agent",
        "aggregated_output": "BULK\n[main 1a2b3c4] x\nNo space left on device", "exit_code": code,
    });
    over(from, to, item)
}

/// Commands that go on, by their numbers.
pub fn state(at: i64, full: bool, sessions: Value) -> Value {
    let state = json!({ "command_sessions": { "sessions": sessions }, "other": {} });
    event(at, "world_state", json!({ "full": full, "state": state }))
}

pub fn read(lines: &[Value]) -> Log {
    let mut reader = Reader::new("a");
    for line in lines {
        let line = line.to_string();
        assert!(items::is_one(&line) || is_useful(&line), "{line}");
        reader.line(&line);
    }
    reader.finish()
}

/// `&` is a command in the background, as in a shell.
pub fn short(act: &Act) -> String {
    let what = match &act.what {
        What::Ran {
            command,
            background,
            ..
        } => format!("{command}{}", if *background { " &" } else { "" }),
        What::Edited { path, .. } => format!("edits {}", path.replace('\\', "/")),
        What::Called { server, tool } => format!("{server}.{tool}"),
        What::Committed { commit, .. } => commit.clone(),
        What::Other { name } => format!("({name})"),
        other => format!("{other:?}"),
    };
    format!("{} {:?}: {what}", act.id, act.end)
}

pub fn acts(lines: &[Value]) -> Vec<String> {
    read(lines).acts.iter().map(|act| short(act)).collect()
}
