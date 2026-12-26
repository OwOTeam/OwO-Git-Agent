//! Calls without a script, older versions, and records that go on with a newer
//! one. Nothing may count twice.

use super::lines::*;
use super::*;

#[test]
fn calls_without_a_script_name_the_background_in_every_version() {
    let command = json!({ "cmd": "git commit -m x" });
    let poll = json!({ "session_id": 7, "chars": "" });
    let old = [
        begins("0.140.0"),
        calls(1000, "c1", "exec_command", command),
        told(11_000, "c1", "Process running with session ID 7", ""),
        calls(12_000, "c2", "write_stdin", poll),
        told(
            20_000,
            "c2",
            "Process exited with code 1",
            "[main 1a2b3c4] x",
        ),
    ];
    assert_eq!(acts(&old[..3]), ["c1 Running: git commit -m x &"]);
    let ended = [
        "c1 Failed: git commit -m x &",
        "c2 Done: (write_stdin)",
        "c1:1a2b3c4 Done: 1a2b3c4",
    ];
    assert_eq!(acts(&old), ended);
    assert!(!read(&old).unsaid);

    // Newer ones tell the same once more.
    let runs = json!({ "7": { "status": "Running" } });
    let mut new = old.to_vec();
    new[0] = begins(NEW);
    new.insert(4, ran(1100, 19_900, "c1", "git commit -m x", "7", 1));
    new.insert(3, state(11_100, false, runs));
    let ended = [
        "c1 Failed: git commit -m x &",
        "c2 Done: (write_stdin)",
        "c1:1a2b3c4 Done: 1a2b3c4",
    ];
    assert_eq!(acts(&new), ended);
}

#[test]
fn a_call_and_its_end_are_the_same_thing() {
    let patch = "*** Begin Patch\n*** Update File: a.rs\n*** End Patch";
    let patch = json!({ "type": "custom_tool_call", "name": "apply_patch", "call_id": "c1", "input": patch });
    let changes = json!({ "/p/a.rs": { "type": "update", "unified_diff": "" } });
    let find = json!({ "server": "docs", "tool": "find", "arguments": {} });
    let lines = [
        event(0, "session_meta", json!({ "id": "a", "cwd": "/p" })),
        event(1000, "response_item", patch),
        event(
            1100,
            "event_msg",
            json!({ "type": "patch_apply_end", "call_id": "c1", "changes": changes, "success": true }),
        ),
        event(
            1200,
            "response_item",
            json!({ "type": "custom_tool_call_output", "call_id": "c1", "output": "Exit code: 0" }),
        ),
        calls(2000, "c2", "mcp__docs__find", json!({})),
        event(
            2100,
            "event_msg",
            json!({ "type": "mcp_tool_call_end", "call_id": "c2", "invocation": find.clone(), "duration": { "secs": 0, "nanos": 1 }, "result": { "Ok": { "content": [], "isError": true } } }),
        ),
        event(2200, "response_item", output("c2", "")),
        // A script in such a record: only here the end is all there is.
        event(
            3100,
            "event_msg",
            json!({ "type": "mcp_tool_call_end", "call_id": "exec-1", "invocation": find, "duration": { "secs": 1, "nanos": 1 }, "result": { "Err": "no" } }),
        ),
        calls(4000, "c3", "exec_command", json!({ "cmd": "ls" })),
        ran(4100, 4200, "c3", "ls", "1", 0),
        told(4300, "c3", "Process exited with code 0", ""),
    ];
    let wanted = [
        "c1 Done: edits /p/a.rs",
        "c2 Failed: docs.find",
        "exec-1 Failed: docs.find",
        "c3 Done: ls",
    ];
    assert_eq!(acts(&lines), wanted);
}

#[test]
fn an_older_version_only_has_the_script() {
    let done = "Script completed";
    let packed = json!({ "exit_code": 1, "output": "x\n[main 1a2b3c4] x" }).to_string();
    let lines = [
        begins(OLD),
        script(1000, "c1", &runs("cargo test")),
        answers(5000, "c1", done, "fine"),
        script(6000, "c2", &runs("git commit -m x")),
        answers(7000, "c2", done, &packed),
        script(
            8000,
            "c3",
            "text(await tools.exec_command({cmd: command}));",
        ),
        answers(9000, "c3", done, ""),
        script(9100, "c4", &runs("make")),
        answers(9200, "c4", "Script terminated", ""),
        // It goes on with a newer version.
        script(10_000, "c5", &runs("ls")),
        ran(10_100, 10_200, "exec-5", "ls", "1", 0),
        answers(10_300, "c5", done, ""),
    ];
    let wanted = [
        "c1 Unclear: cargo test",
        "c2 Failed: git commit -m x",
        "c2:1a2b3c4 Done: 1a2b3c4",
        "c3 Done: (exec)",
        "c4 Stopped: make",
        "exec-5 Done: ls",
    ];
    assert_eq!(acts(&lines), wanted);
    assert!(read(&lines).unsaid);
    // The first end can also come after the script.
    let mut late = lines[..3].to_vec();
    late.push(ran(1100, 5200, "exec-1", "cargo test", "1", 0));
    assert_eq!(acts(&late), ["exec-1 Done: cargo test"]);
}
