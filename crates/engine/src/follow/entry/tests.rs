use super::*;

const PROGRAM: &str = "/home/o'neil/my programs/owo-git-agent";
const BOTH: [Agent; 2] = [Agent::Claude, Agent::Codex];

fn step(agent: Agent) -> Hook {
    Hook::new(agent, Purpose::Step)
}

fn edited(before: &Value, agent: Agent, program: Option<&str>) -> Value {
    let mut content = before.as_object().unwrap().clone();
    edit(&mut content, step(agent), program.map(Path::new)).unwrap();
    Value::Object(content)
}

fn added(before: &Value, agent: Agent) -> Value {
    edited(before, agent, Some(PROGRAM))
}

fn own() -> Value {
    json!({ "matcher": "Bash", "hooks": [{ "type": "command", "command": "mine.sh" }] })
}

#[test]
fn comes_last_and_goes_again_without_a_trace() {
    for agent in BOTH {
        for before in [
            json!({}),
            json!({ "model": "x", "hooks": { "Stop": [], "Other": 3 }, "env": { "A": "1" } }),
            json!({ "hooks": { "PreToolUse": [own(), own()], "Stop": [own()] }, "z": [1.5, null] }),
        ] {
            let after = added(&before, agent);
            for event in step(agent).events() {
                let groups = after["hooks"][*event].as_array().unwrap();
                assert!(is_ours(&groups.last().unwrap()["hooks"][0]), "{event}");
                let ours = handlers(&after["hooks"][*event]).filter(|one| is_ours(one));
                assert_eq!(ours.count(), 1);
            }
            assert_eq!(added(&after, agent), after, "twice is once");
            let mut gone = edited(&after, agent, None);
            // The one thing that is not put back: a list without anything in it.
            if before["hooks"].get("Stop") == Some(&json!([])) {
                gone["hooks"]["Stop"] = json!([]);
            }
            assert_eq!(gone, before);
        }
    }
}

#[test]
fn what_the_user_added_later_keeps_its_place_for_codex() {
    let mut content = added(&json!({}), Agent::Codex);
    content["hooks"]["Stop"].as_array_mut().unwrap().push(own());
    let gone = edited(&content, Agent::Codex, None);
    assert_eq!(
        gone,
        json!({ "hooks": { "Stop": [{ "hooks": [] }, own()] } })
    );
    // The gap is used again, and does not grow.
    assert_eq!(
        added(&gone, Agent::Codex)["hooks"]["Stop"],
        content["hooks"]["Stop"]
    );
    // Claude Code does not count.
    let mut content = added(&json!({}), Agent::Claude);
    content["hooks"]["Stop"].as_array_mut().unwrap().push(own());
    let gone = edited(&content, Agent::Claude, None);
    assert_eq!(gone, json!({ "hooks": { "Stop": [own()] } }));
}

#[test]
fn a_program_that_was_moved_is_followed_in_its_place() {
    for agent in BOTH {
        let mut old = edited(&json!({}), agent, Some("/old/owo-git-agent"));
        let stop = old["hooks"]["Stop"].as_array_mut().unwrap();
        stop.push(own());
        // Somebody has copied it.
        let twice = stop[0].clone();
        stop.push(twice);
        let new = added(&old, agent);
        let ours: Vec<&Value> = handlers(&new["hooks"]["Stop"])
            .filter(|one| is_ours(one))
            .collect();
        assert_eq!(ours, [&handler(agent, "Stop", Path::new(PROGRAM))]);
        assert!(!new.to_string().contains("/old/"));
        assert!(new["hooks"]["Stop"].as_array().unwrap().contains(&own()));
    }
}

#[test]
fn another_handler_in_the_same_group_stays() {
    let mut content = added(&json!({}), Agent::Claude);
    let mine = own()["hooks"][0].clone();
    let group = content["hooks"]["Stop"][0]["hooks"].as_array_mut();
    group.unwrap().push(mine.clone());
    let gone = edited(&content, Agent::Claude, None);
    assert_eq!(gone, json!({ "hooks": { "Stop": [{ "hooks": [mine] }] } }));
}

#[test]
fn a_strange_file_is_not_written() {
    let folder = tempfile::tempdir().unwrap();
    let program = Path::new(PROGRAM);
    for text in [
        "{ // a remark\n}",
        "[]",
        "{ \"hooks\": [] }",
        "{ \"hooks\": { \"Stop\": {} } }",
        "{ \"a\": 1, }",
    ] {
        let file = folder.path().join("settings.json");
        std::fs::write(&file, text).unwrap();
        let error = set(step(Agent::Claude), folder.path(), Some(program)).unwrap_err();
        assert_eq!(error.code, "skill_settings_unreadable", "{text}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
}

#[cfg(unix)]
#[test]
fn everything_else_in_the_file_stays_letter_by_letter() {
    let folder = tempfile::tempdir().unwrap();
    let program = Path::new(PROGRAM);
    for text in [
        "{\n\t\"model\": \"ü\",\n\t\"hooks\": {\n\t\t\"Notification\": []\n\t},\n\t\"list\": [\n\t\t1\n\t]\n}",
        "{\r\n    \"b\": 1,\r\n    \"a\": {}\r\n}\r\n",
        "{\n  \"b\": 1\n}\n",
        // Lists in one line, two keys with the same name, all in one line.
        "{\n  \"allow\": [\"Bash(ls)\", \"Read\"],\n  \"a\": 1, \"a\": 2\n}\n",
        "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"a\"}]}]},\"b\":[1,2.50]}",
    ] {
        for (agent, name) in [
            (Agent::Claude, "settings.json"),
            (Agent::Codex, "hooks.json"),
        ] {
            let file = folder.path().join(name);
            std::fs::write(&file, text).unwrap();
            set(step(agent), folder.path(), Some(program)).unwrap();
            assert_eq!(
                look(step(agent), folder.path(), program).unwrap().state,
                HookState::On
            );
            let changed = std::fs::read_to_string(&file).unwrap();
            assert!(changed.contains("agent-step"));
            let others = text.lines().filter(|line| !line.contains("hooks"));
            for line in others.map(|line| line.trim_end_matches(['}', ']'])) {
                assert!(changed.contains(line), "{line} is not in {changed}");
            }
            set(step(agent), folder.path(), None).unwrap();
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        }
    }
}

#[test]
fn a_file_without_a_hook_of_ours_need_not_be_understood() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    let text = "{ // a remark\n}";
    std::fs::write(&file, text).unwrap();
    set(step(Agent::Claude), folder.path(), None).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    // But then somebody has to look at it.
    std::fs::write(&file, "{ // agent-step\n}").unwrap();
    let error = set(step(Agent::Claude), folder.path(), None).unwrap_err();
    assert_eq!(error.code, "skill_settings_unreadable");
}

#[cfg(unix)]
#[test]
fn says_how_the_entry_stands() {
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path();
    let program = Path::new(PROGRAM);
    let state = |program| look(step(Agent::Claude), place, program).unwrap();
    assert_eq!(state(program).state, HookState::Off);
    // Nothing to take out, so there is no file either.
    set(step(Agent::Claude), place, None).unwrap();
    assert!(!place.join("settings.json").exists());
    set(step(Agent::Claude), place, Some(program)).unwrap();
    assert_eq!(state(program).state, HookState::On);
    assert_eq!(
        state(Path::new("/new/owo-git-agent")).state,
        HookState::Outdated
    );
    let file = place.join("settings.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut content: Value = serde_json::from_str(&text).unwrap();
    content["hooks"].as_object_mut().unwrap().remove("Stop");
    content["disableAllHooks"] = json!(true);
    std::fs::write(&file, content.to_string()).unwrap();
    let seen = state(program);
    assert_eq!((seen.state, seen.silenced), (HookState::Outdated, true));
}

#[cfg(unix)]
#[test]
fn a_link_stays_a_link() {
    let folder = tempfile::tempdir().unwrap();
    let (real, link) = (
        folder.path().join("real.json"),
        folder.path().join("settings.json"),
    );
    std::fs::write(&real, "{}").unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    set(step(Agent::Claude), folder.path(), Some(Path::new(PROGRAM))).unwrap();
    assert!(link.symlink_metadata().unwrap().is_symlink());
    assert!(
        std::fs::read_to_string(&real)
            .unwrap()
            .contains("agent-step")
    );
}

#[cfg(unix)]
#[test]
fn codex_gets_no_second_place_for_hooks() {
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path();
    let config = place.join("config.toml");
    let hook = "[[hooks.Stop]]\n[[hooks.Stop.hooks]]\ntype = \"command\"\ncommand = \"a\"\n";
    std::fs::write(&config, hook).unwrap();
    let error = set(step(Agent::Codex), place, Some(Path::new(PROGRAM))).unwrap_err();
    assert_eq!(error.code, "hooks_elsewhere");
    assert!(!place.join("hooks.json").exists());
    // What Codex notes there about the hooks is none itself.
    std::fs::write(&config, "[hooks.state.\"/a:stop:0:0\"]\nenabled = true\n").unwrap();
    set(step(Agent::Codex), place, Some(Path::new(PROGRAM))).unwrap();
    assert!(place.join("hooks.json").exists());
}

#[test]
fn claude_code_does_not_wait_and_codex_only_shortly() {
    let of = |agent, event| handler(agent, event, Path::new(PROGRAM));
    assert_eq!(of(Agent::Claude, "PreToolUse")["async"], true);
    assert_eq!(of(Agent::Claude, "SessionEnd").get("async"), None);
    assert_eq!(of(Agent::Codex, "PreToolUse").get("async"), None);
    assert_eq!(of(Agent::Codex, "SessionEnd")["timeout"], 1);
}

#[test]
fn windows_starts_the_program_without_a_console() {
    let program = Path::new("owo-git-agent.exe");
    let handler = on_windows(Agent::Claude, "Stop", program);
    assert_eq!(handler["command"], "owo-git-agent-start.exe");
    assert_eq!(handler["args"], json!(["agent-step", "claude"]));
    assert!(is_ours(&handler));
}

/// What the agents do with the line, with a script in place of the program.
#[cfg(unix)]
mod in_a_shell {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Output, Stdio};

    use super::*;

    fn run(shell: &str, program: &Path, message: &[u8]) -> Output {
        let mut child = Command::new(shell)
            .args(["-c", &line(Agent::Codex, program)])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // More than fits into a pipe. It must not break.
        child.stdin.take().unwrap().write_all(message).unwrap();
        child.wait_with_output().unwrap()
    }

    #[test]
    fn says_nothing_and_never_fails() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("it's $HOME `here`");
        std::fs::create_dir(&place).unwrap();
        let program = place.join("owo-git-agent");
        let heard = folder.path().join("heard");
        let message = vec![b'x'; 300_000];
        let shells = ["/bin/sh", "/bin/bash", "/bin/zsh", "/usr/bin/fish"];
        for shell in shells.into_iter().filter(|shell| Path::new(shell).exists()) {
            let is_silent = |output: Output| {
                assert!(output.status.success(), "{shell}");
                assert!(
                    output.stdout.is_empty() && output.stderr.is_empty(),
                    "{shell}"
                );
            };
            let _ = std::fs::remove_file(&program);
            is_silent(run(shell, &program, &message));
            for (script, expected) in [
                (
                    "echo loud; echo loud >&2; echo \"$@\" >\"$HEARD\"; wc -c | tr -d ' ' >>\"$HEARD\"",
                    "codex",
                ),
                ("exit 2", ""),
                ("kill -9 $$", ""),
            ] {
                let heard = heard.display();
                let script = format!("#!/bin/sh\nHEARD='{heard}'\n{script}\n");
                std::fs::write(&program, script).unwrap();
                let rights = std::fs::Permissions::from_mode(0o755);
                std::fs::set_permissions(&program, rights).unwrap();
                is_silent(run(shell, &program, &message));
                let said = std::fs::read_to_string(heard.to_string()).unwrap_or_default();
                if !expected.is_empty() {
                    assert_eq!(said, "agent-step codex\n300000\n", "{shell}");
                }
            }
        }
    }
}
