use super::*;
use serde_json::json;

/// The tool, whether it runs in any case, and the command or the whole input.
fn read(source: &str) -> Vec<(String, bool, Value)> {
    let calls = calls(source).into_iter().map(|call| {
        let command = call.input.get("cmd").cloned();
        (call.tool, call.sure, command.unwrap_or(call.input))
    });
    calls.collect()
}

fn one(source: &str) -> (String, bool, Value) {
    let all = read(source);
    assert_eq!(all.len(), 1, "{source}: {all:?}");
    all.into_iter().next().unwrap()
}

fn command(text: &str, sure: bool) -> (String, bool, Value) {
    ("exec_command".to_owned(), sure, json!(text))
}

#[test]
fn reads_what_stands_there_literally() {
    // As the program writes it, and as people would.
    for source in [
        r#"const r = await tools.exec_command({"cmd":"cargo test -p \"a\"","workdir":"/p","yield_time_ms":10000}); text(r.output);"#,
        r#"text(await tools.exec_command({ workdir: "/p", cmd: 'cargo test -p "a"', }))"#,
        "// @exec: {\"yield_time_ms\": 30000}\n/* \"don't\" */ await tools.exec_command({cmd: `cargo test -p \"a\"`})",
        r#"await tools.exec_command({cmd:"cargo\u0020te\x73t -p \"a\"", tty: false, max_output_tokens: -1})"#,
    ] {
        assert_eq!(
            one(source),
            command("cargo test -p \"a\"", true),
            "{source}"
        );
    }
    let patch = "*** Begin Patch\n*** Update File: a\n*** End Patch";
    let source = format!("await tools.apply_patch({});", json!(patch));
    let expected = ("apply_patch".to_owned(), true, json!(patch));
    assert_eq!(one(&source), expected);
    let source = "await tools.update_plan({plan:[{step:'Read', status:'completed',},{step:\"Sort\\ud83d\\ude00\",status:\"pending\"}], explanation: why});";
    let plan = json!([{ "step": "Read", "status": "completed" }, { "step": "Sort😀", "status": "pending" }]);
    assert_eq!(
        one(source).2,
        json!({ "plan": plan, "explanation": Value::Null })
    );
}

#[test]
fn what_is_only_known_when_it_runs_stays_open() {
    for input in [
        "command",
        "{cmd}",
        "{...all}",
        "{cmd: \"ls \" + folder}",
        "{cmd: `ls ${folder}`}",
        "{cmd: `ls ${list.map(one => `${one[\"}`\"]}`)}`}",
        "{cmd: \"ls\"",
        "{[key]: \"ls\"}",
    ] {
        let source =
            format!("await tools.exec_command({input}); await tools.mcp__a__b({{\"n\":1}});");
        let all = calls(&source);
        assert_eq!(all[0].input.get("cmd").and_then(Value::as_str), None);
        // Whatever stands behind it is not lost.
        if input != "{cmd: \"ls\"" {
            let expected = Call {
                tool: "mcp__a__b".to_owned(),
                input: json!({ "n": 1 }),
                sure: true,
            };
            assert_eq!(all[1..], [expected], "{source}");
        }
    }
}

#[test]
fn says_what_runs_in_any_case() {
    let call = "tools.exec_command({cmd: \"ls\"})";
    for (source, sure) in [
        ("const [a, b] = await Promise.all([$]);", true),
        ("const n = [1].map(x => x + 1); await $;", true),
        ("const s = a?.b ? 1 : 2; await $;", true),
        ("const s = a && b; text(s); await $;", true),
        ("const o = {for: 1}.for; await $;", false),
        ("s.replace(/[/\"]/g, ''); await $;", true),
        ("const half = n / 2; const s = '/'; await $;", true),
        ("if (a) await $;", false),
        ("if (a) { b(); } await $;", false),
        ("for (const x of y) { await $; }", false),
        ("try { await $; } catch {}", false),
        ("a && await $;", false),
        ("a ? await $ : 0;", false),
        ("const run = () => $;", false),
        ("const run = async () => { a(); await $; };", false),
        ("text(1); exit(); await $;", false),
    ] {
        let source = source.replace('$', call);
        assert_eq!(one(&source), command("ls", sure), "{source}");
    }
}

#[test]
fn words_about_a_call_are_no_call() {
    for source in [
        "",
        "text('tools.exec_command({cmd: \"ls\"})');",
        "// tools.exec_command({cmd: \"ls\"})",
        "text(`tools.exec_command({cmd: \"ls\"})`);",
        "my.tools.exec_command({cmd: \"ls\"});",
        "const run = tools.exec_command;",
        "ALL_TOOLS.filter(x => /exec_command/.test(x.name));",
    ] {
        assert_eq!(calls(source), [], "{source}");
    }
}

#[test]
fn a_strange_script_ends_as_well() {
    let deep = "[".repeat(10_000);
    for source in [
        format!("tools.a({deep}"),
        format!("tools.a({}", "{a:".repeat(10_000)),
        format!("tools.a({}", "`${".repeat(10_000)),
        format!("tools.a({}", "tools.a(".repeat(10_000)),
        "tools.a({:,;)]}\\".to_owned(),
        "tools.a(\"\\u{\\u12\\x\\".to_owned(),
        "tools.a({\"a\" \"b\"} ) ] }; '".to_owned(),
    ] {
        assert!(!calls(&source).is_empty());
    }
}
