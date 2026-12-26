//! Newer versions call their tools from a script.

use owo_git_domain::time::rfc3339_exact;

use super::lines::*;
use super::*;

#[test]
fn a_command_of_a_script_is_there_once_and_from_its_beginning() {
    let lines = [
        begins(NEW),
        script(1000, "c1", &runs("cargo test")),
        ran(1200, 5000, "exec-1", "cargo test", "7", 1),
        answers(5100, "c1", "Script completed", "failed"),
    ];
    assert_eq!(acts(&lines[..2]), ["c1 Running: cargo test"]);
    let between = ["exec-1 Failed: cargo test", "c1:next Running: (exec)"];
    assert_eq!(acts(&lines[..3]), between);
    let log = read(&lines);
    assert_eq!(acts(&lines), ["exec-1 Failed: cargo test"]);
    let act = &log.acts[0];
    let times = (&act.from[..], act.to.as_deref());
    let (from, to) = (rfc3339_exact(time(1200)), rfc3339_exact(time(5000)));
    assert_eq!(times, (&from[..], Some(&to[..])));
    // What it printed is only looked at.
    assert!(log.full.contains("exec-1") && !log.unsaid);
    assert!(!format!("{log:?}").contains("BULK"));
}

#[test]
fn everything_in_a_script_is_told_by_what_is_over() {
    let source = "const all = await Promise.all([\n\
        tools.exec_command({cmd: \"git commit -m x\"}),\n\
        tools.mcp__my_docs__find({query: \"a\"}),\n]);\n\
        for (const file of files) { await tools.exec_command({cmd: `cat ${file}`}); }\n\
        await tools.apply_patch(patch);";
    let change = json!({
        "type": "FileChange", "id": "exec-5", "status": "completed",
        "changes": {
            "/p/a.rs": { "type": "update", "unified_diff": "BULK", "move_path": "/p/b.rs" },
            "/p/c.rs": { "type": "add", "content": "BULK" },
        },
    });
    let found = json!({
        "type": "McpToolCall", "id": "exec-2", "server": "my-docs", "tool": "find",
        "arguments": { "query": "a" }, "status": "completed", "result": { "content": ["BULK"] },
    });
    let lines = [
        begins(NEW),
        script(1000, "c1", source),
        over(1100, 1300, found),
        ran(1100, 1500, "exec-1", "git commit -m x", "1", 0),
        ran(1600, 1700, "exec-3", "cat a.rs", "2", 0),
        ran(1800, 1900, "exec-4", "cat b.rs", "3", 0),
        over(2000, 2000, change),
        answers(2100, "c1", "Script completed", ""),
    ];
    let wanted = [
        "exec-2 Done: my-docs.find",
        "exec-1 Done: git commit -m x",
        "exec-1:1a2b3c4 Done: 1a2b3c4",
        "exec-3 Done: cat a.rs",
        "exec-4 Done: cat b.rs",
        "exec-5 Done: edits /p/a.rs",
        "exec-5:0 Done: edits /p/b.rs",
        "exec-5:1 Done: edits /p/c.rs",
    ];
    assert_eq!(acts(&lines), wanted);
    assert!(!format!("{:?}", read(&lines)).contains("BULK"));
}

#[test]
fn a_command_that_the_user_typed_is_not_from_the_agent() {
    let mut own = ran(1200, 5000, "exec-1", "cargo test", "7", 0);
    own["payload"]["item"]["source"] = json!("user_shell");
    assert_eq!(acts(&[begins(NEW), own]), Vec::<String>::new());
}

#[test]
fn a_command_goes_on_in_the_background() {
    let lines = [
        begins(NEW),
        script(1000, "c1", &runs("npm run dev")),
        answers(11_300, "c1", "Script completed", "ready"),
        state(
            11_400,
            false,
            json!({ "7": { "session_id": 7, "status": "Running" } }),
        ),
        script(15_000, "c2", &runs("ls")),
        ran(15_100, 15_200, "exec-2", "ls", "8", 0),
        answers(15_300, "c2", "Script completed", ""),
        ran(1200, 60_000, "exec-1", "npm run dev", "7", -1),
        state(61_000, false, json!({ "7": null })),
    ];
    // As long as it runs, only its number is told, and the script has its words.
    let running = read(&lines[..4]);
    let act = short(&running.acts[0]);
    assert!(act.starts_with("session:7:") && act.ends_with(" Running: npm run dev &"));
    assert_eq!(running.acts[0].from, rfc3339_exact(time(1000)));
    assert_eq!(acts(&lines[..7]).len(), 2);
    let wanted = ["exec-1 Stopped: npm run dev &", "exec-2 Done: ls"];
    assert_eq!(acts(&lines), wanted);
    // Versions before 0.176 have no such state. Then the times say it.
    let without: Vec<Value> = lines
        .iter()
        .filter(|line| line["type"] != "world_state")
        .cloned()
        .collect();
    assert_eq!(
        acts(&without),
        ["exec-2 Done: ls", "exec-1 Stopped: npm run dev &"]
    );
}

#[test]
fn an_end_that_is_told_a_little_late_is_no_background() {
    let lines = [
        begins(NEW),
        script(1000, "c1", &runs("ls")),
        answers(5000, "c1", "Script completed", ""),
        ran(1100, 5390, "exec-1", "ls", "1", 0),
    ];
    assert_eq!(acts(&lines), ["exec-1 Done: ls"]);
}

#[test]
fn numbers_without_words_stay_without_words() {
    let two = "tools.exec_command({cmd: \"make a\"}); await tools.exec_command({cmd: \"make b\"});";
    let runs = json!({ "status": "Running" });
    let lines = [
        begins(NEW),
        script(1000, "c1", two),
        answers(11_000, "c1", "Script completed", ""),
        state(
            11_100,
            false,
            json!({ "7": runs.clone(), "8": runs.clone() }),
        ),
        // Something else has changed, and then 8 is over.
        state(12_000, false, json!({ "7": { "in_use": true } })),
        state(13_000, false, json!({ "8": { "status": "Exited" } })),
        ran(1100, 12_900, "exec-2", "make b", "8", 0),
        event(
            14_000,
            "world_state",
            json!({ "full": true, "state": { "other": {} } }),
        ),
    ];
    let ends = |lines: &[Value]| {
        let log = read(lines);
        let ends = log.acts.iter().map(|act| {
            let words = short(act);
            (act.end, words.split_once(": ").unwrap().1.to_owned())
        });
        ends.collect::<Vec<_>>()
    };
    let nameless = || " &".to_owned();
    let both = [(End::Running, nameless()), (End::Running, nameless())];
    assert_eq!(ends(&lines[..5]), both);
    assert_eq!(ends(&lines[..6])[1], (End::Unclear, nameless()));
    assert_eq!(ends(&lines[..7])[1], (End::Done, "make b &".to_owned()));
    // Codex was started again and knows nothing of the other one.
    assert_eq!(ends(&lines)[0], (End::Unclear, nameless()));
}

#[test]
fn a_script_that_takes_long_gives_the_word_back() {
    let lines = [
        begins(NEW),
        script(1000, "c1", &runs("cargo test")),
        answers(31_000, "c1", "Script running with cell ID 3", ""),
        calls(32_000, "c2", "wait", json!({ "cell_id": "3" })),
        ran(1100, 50_000, "exec-1", "cargo test", "7", 0),
        answers(50_100, "c2", "Script completed", ""),
    ];
    let waiting = ["c2 Running: (wait)", "c1 Running: cargo test &"];
    assert_eq!(acts(&lines[..4]), waiting);
    let wanted = ["c2 Done: (wait)", "exec-1 Done: cargo test &"];
    assert_eq!(acts(&lines), wanted);
}

#[test]
fn a_script_ends_with_its_turn() {
    let stop = |at: i64| event(at, "event_msg", json!({ "type": "turn_aborted" }));
    let mut lines = vec![
        begins(NEW),
        script(1000, "c1", &runs("make")),
        stop(5000),
        script(6000, "c2", "text(ALL_TOOLS);"),
        stop(7000),
    ];
    let wanted = ["c1 Stopped: make", "c2 Stopped: (exec)"];
    assert_eq!(acts(&lines), wanted);
    // The end of the command is written down after that.
    lines.push(ran(1100, 5100, "exec-1", "make", "7", -1));
    let wanted = ["exec-1 Stopped: make", "c2 Stopped: (exec)"];
    assert_eq!(acts(&lines), wanted);
}

#[test]
fn a_script_can_change_the_plan_and_say_something_in_between() {
    let source = "await tools.update_plan({plan: [{step: \"Read\", status: \"in_progress\"}]});\n\
        notify(\"on it\"); await tools.view_image({path: \"a.png\"});";
    let lines = [
        begins(NEW),
        script(1000, "c1", source),
        event(
            2000,
            "response_item",
            json!({ "type": "custom_tool_call_output", "call_id": "c1", "output": "on it" }),
        ),
        answers(3000, "c1", "Script completed", ""),
        // Records can say a call twice.
        script(1000, "c1", source),
    ];
    let log = read(&lines);
    assert_eq!(log.step.as_deref(), Some("Read"));
    let ids: Vec<_> = log.acts.iter().map(|act| (&act.id[..], act.end)).collect();
    assert_eq!(ids, [("c1:plan", End::Done), ("c1", End::Done)]);
    assert_eq!(short(&log.acts[1]), "c1 Done: (view_image)");
    assert_eq!(acts(&lines[..3]).len(), 2);
}
