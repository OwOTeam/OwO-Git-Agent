//! The entry that holds commands of Git until the user has decided (ADR-0072).
//! It stands apart from the one for the steps, whose text must not change.
//!
//! Tried on 2026-12-26 with Claude Code 2.1.358 and Codex 0.180.0: both wait as
//! long as `timeout` says, also longer than ten minutes, both do what a "deny"
//! says, and both run the command when the time is over.

use std::path::Path;

use owo_git_domain::board::Agent;
use owo_git_domain::hold::HOOK_LIMIT;
use serde_json::{Value, json};

use super::{name_of, windows};

/// `owo-git-agent agent-hold claude`. The same goes for it as for `agent-step`:
/// Codex asks the user again when a single letter is different.
pub(crate) const VERB: &str = "agent-hold";
const WRAPPER: &str = "/bin/sh -c 'test -x \"$0\" && \"$0\" agent-hold ";
pub(super) const EVENTS: &[&str] = &["PreToolUse"];
/// The agent shows it while the hook runs, or else nobody would know why it
/// stands still.
const STATUS: &str = "Git commands that change something wait for you in OwO! Git Agent";

/// The hook runs before each of these tools, so the others lose no time.
pub(super) fn matcher(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "Bash|PowerShell|Monitor",
        Agent::Codex => "Bash",
    }
}

pub(super) fn handler(agent: Agent, program: &Path) -> Value {
    let mut handler = match cfg!(windows) {
        true => windows::entry(agent, VERB, program),
        false => json!({ "type": "command", "command": line(agent, program) }),
    };
    handler["timeout"] = json!(HOOK_LIMIT);
    handler["statusMessage"] = json!(STATUS);
    handler
}

/// Only what the program prints counts. If it is gone, is broken, or is an older
/// one that does not know this word, the command runs as if there were no hook:
/// a 2 at the end would stop every command of the agent.
fn line(agent: Agent, program: &Path) -> String {
    let program = program.to_string_lossy().replace('\'', r"'\''");
    let name = name_of(agent);
    format!("{WRAPPER}{name} 2>/dev/null || cat >/dev/null; exit 0' '{program}'")
}

/// Whatever program it leads to: the user may have moved it.
pub(super) fn is_ours(handler: &Value) -> bool {
    let command = handler["command"].as_str().unwrap_or_default();
    command.starts_with(WRAPPER) || windows::is_ours(handler, VERB)
}

#[cfg(all(test, unix))]
mod tests {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Output, Stdio};

    use super::super::{Hook, HookState, Purpose, look, set};
    use super::*;

    const PROGRAM: &str = "/home/o'neil/owo-git-agent";

    fn hold(agent: Agent) -> Hook {
        Hook::new(agent, Purpose::Hold)
    }

    #[test]
    fn the_text_never_changes() {
        // Codex would ask everybody again. A new version of the hook needs a word
        // of its own.
        assert_eq!(
            handler(Agent::Codex, Path::new(PROGRAM)),
            json!({
                "type": "command",
                "command": "/bin/sh -c 'test -x \"$0\" && \"$0\" agent-hold codex 2>/dev/null \
                    || cat >/dev/null; exit 0' '/home/o'\\''neil/owo-git-agent'",
                "timeout": 660,
                "statusMessage":
                    "Git commands that change something wait for you in OwO! Git Agent",
            })
        );
        let step = super::super::line(Agent::Claude, Path::new("/a"));
        assert_eq!(
            step,
            "/bin/sh -c '{ test -x \"$0\" && \"$0\" agent-step claude || cat; } \
             >/dev/null 2>&1; exit 0' '/a'"
        );
    }

    #[test]
    fn stands_beside_the_other_one() {
        for (agent, name) in [
            (Agent::Claude, "settings.json"),
            (Agent::Codex, "hooks.json"),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let (place, file) = (folder.path(), folder.path().join(name));
            let program = Path::new(PROGRAM);
            let state = |hook| look(hook, place, program).unwrap().state;
            let step = Hook::new(agent, Purpose::Step);
            set(step, place, Some(program)).unwrap();
            let content = || -> Value {
                serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap()
            };
            let before = content();
            assert_eq!(
                (state(step), state(hold(agent))),
                (HookState::On, HookState::Off)
            );
            set(hold(agent), place, Some(program)).unwrap();
            assert_eq!(
                (state(step), state(hold(agent))),
                (HookState::On, HookState::On)
            );
            let both = std::fs::read_to_string(&file).unwrap();
            set(hold(agent), place, Some(program)).unwrap();
            assert_eq!(
                std::fs::read_to_string(&file).unwrap(),
                both,
                "twice is once"
            );
            let groups = content()["hooks"]["PreToolUse"].clone();
            assert_eq!(groups.as_array().unwrap().len(), 2);
            assert_eq!(groups[1]["matcher"], matcher(agent));
            set(step, place, None).unwrap();
            assert_eq!(
                (state(step), state(hold(agent))),
                (HookState::Off, HookState::On)
            );
            if agent == Agent::Codex {
                assert_eq!(content()["hooks"]["PreToolUse"][1], groups[1]);
            }
            set(step, place, Some(program)).unwrap();
            set(hold(agent), place, None).unwrap();
            assert_eq!(
                (state(step), state(hold(agent))),
                (HookState::On, HookState::Off)
            );
            // The events can come in another order: Codex remembers its yes by
            // the name of the event and the place within it.
            assert_eq!(content(), before);
            // The first one leaves a gap for Codex. With the second, it goes.
            set(hold(agent), place, Some(program)).unwrap();
            set(step, place, None).unwrap();
            set(hold(agent), place, None).unwrap();
            assert_eq!(content().get("hooks"), None);
        }
    }

    #[test]
    fn an_older_place_of_the_program_is_followed() {
        let folder = tempfile::tempdir().unwrap();
        let program = Path::new(PROGRAM);
        for agent in [Agent::Claude, Agent::Codex] {
            set(
                hold(agent),
                folder.path(),
                Some(Path::new("/old/owo-git-agent")),
            )
            .unwrap();
            let state = || look(hold(agent), folder.path(), program).unwrap().state;
            assert_eq!(state(), HookState::Outdated);
            set(hold(agent), folder.path(), Some(program)).unwrap();
            assert_eq!(state(), HookState::On);
        }
    }

    /// What the agents do with the line, with a script in place of the program.
    #[allow(clippy::unwrap_used)]
    fn run(shell: &str, program: &Path, message: &[u8]) -> Output {
        let mut child = Command::new(shell)
            .args(["-c", &line(Agent::Claude, program)])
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
    fn only_what_the_program_prints_counts() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("it's $HOME `here`");
        std::fs::create_dir(&place).unwrap();
        let program = place.join("owo-git-agent");
        let message = vec![b'x'; 300_000];
        let shells = ["/bin/sh", "/bin/bash", "/bin/zsh", "/usr/bin/fish"];
        for shell in shells.into_iter().filter(|shell| Path::new(shell).exists()) {
            let said = |expected: &str| {
                let output = run(shell, &program, &message);
                assert!(output.status.success(), "{shell}");
                assert!(output.stderr.is_empty(), "{shell}");
                assert_eq!(String::from_utf8_lossy(&output.stdout), expected, "{shell}");
            };
            let _ = std::fs::remove_file(&program);
            said("");
            for (script, expected) in [
                (
                    "cat >/dev/null; echo \"$@\"; echo loud >&2",
                    "agent-hold claude\n",
                ),
                // An older program does not know the word and ends with a 2, which
                // would stop every command.
                ("echo unknown >&2; exit 2", ""),
                ("kill -9 $$", ""),
            ] {
                std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
                let rights = std::fs::Permissions::from_mode(0o755);
                std::fs::set_permissions(&program, rights).unwrap();
                said(expected);
            }
        }
    }
}
