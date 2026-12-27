//! How the agents call this program on Windows. Nothing here asks the system, so
//! it is tested everywhere.

use std::path::Path;

use owo_git_domain::board::Agent;
use serde_json::{Value, json};

use super::name_of;

/// Codex hands a hook to a shell and hides the window (its source, 0.180.0, read
/// on 2026-12-27). That can be PowerShell or `cmd`, so this is a line that means
/// the same to both.
///
/// Tried there with both: a message of 30,000 letters and an answer that is not
/// in English come through letter by letter, also from a folder with spaces and
/// brackets, and it is quiet if the program is gone.
const WRAPPER: &str = "cmd /c if exist ";
/// Seconds. PowerShell alone can take more than one to begin.
const LIMIT: u64 = 10;
/// The most Codex allows where it is about to end.
const SHORT_LIMIT: u64 = 3;

/// Without a limit, and without what else the agent should know.
///
/// For Claude Code the shell can be any of three, and each writes a path in
/// another way. So it starts the program itself: the one without a console, or a
/// black window would flash up each time. A shell would not wait for that one, so
/// Codex gets the other.
pub(super) fn entry(agent: Agent, verb: &str, program: &Path) -> Value {
    if agent == Agent::Codex {
        return json!({ "type": "command", "command": line(agent, verb, program) });
    }
    let program = program.with_file_name("owo-git-agent-start.exe");
    let args = [verb, name_of(agent)];
    json!({ "type": "command", "command": program.to_string_lossy(), "args": args })
}

/// The name of a folder cannot have a `"` there.
fn line(agent: Agent, verb: &str, program: &Path) -> String {
    let (program, name) = (program.display(), name_of(agent));
    format!("{WRAPPER}\"{program}\" \"{program}\" {verb} {name}")
}

/// Every version that is let in there goes on without waiting for a step. Only
/// at the end it would break off what is not over.
pub(super) fn limit_codex(handler: &mut Value, is_end: bool) {
    if !is_end {
        handler["async"] = json!(true);
    }
    handler["timeout"] = json!(if is_end { SHORT_LIMIT } else { LIMIT });
}

/// Whatever program it leads to: the user may have moved it.
pub(super) fn is_ours(handler: &Value, verb: &str) -> bool {
    let command = handler["command"].as_str().unwrap_or_default();
    let is_line = command.starts_with(WRAPPER) && command.contains(&format!("\" {verb} "));
    command.contains("owo-git-agent") && (is_line || handler["args"][0] == verb)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = r"C:\Users\me\OwO! Git Agent\owo-git-agent.exe";

    #[test]
    fn codex_gets_one_line_for_both_shells() {
        let codex = entry(Agent::Codex, "agent-step", Path::new(PROGRAM));
        let path = r#""C:\Users\me\OwO! Git Agent\owo-git-agent.exe""#;
        let line = format!("cmd /c if exist {path} {path} agent-step codex");
        assert_eq!(codex, json!({ "type": "command", "command": line }));
    }

    #[test]
    fn claude_code_starts_the_one_without_a_console() {
        let program = Path::new("owo-git-agent.exe");
        let claude = entry(Agent::Claude, "agent-step", program);
        assert_eq!(claude["command"], "owo-git-agent-start.exe");
        assert_eq!(claude["args"], json!(["agent-step", "claude"]));
    }

    /// As Codex does it, with a script in place of the program.
    #[cfg(windows)]
    #[test]
    fn both_shells_hand_the_answer_on_and_are_quiet_without_a_program() {
        use std::os::windows::process::CommandExt;

        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("it's für (you) & me !");
        std::fs::create_dir(&place).unwrap();
        let program = place.join("owo-git-agent.cmd");
        let run = |name: &str| {
            let line = line(Agent::Codex, "agent-hold", &program);
            let mut shell = std::process::Command::new(name);
            match name {
                "cmd.exe" => shell.args(["/C"]).raw_arg(format!("\"{line}\"")),
                _ => shell.args(["-NoProfile", "-Command", &line]),
            };
            crate::hidden::hide(&mut shell).output().unwrap()
        };
        for shell in ["cmd.exe", "powershell.exe"] {
            let _ = std::fs::remove_file(&program);
            let gone = run(shell);
            assert!(gone.status.success(), "{shell}");
            assert!(gone.stdout.is_empty() && gone.stderr.is_empty(), "{shell}");
            std::fs::write(&program, "@echo said %*\r\n").unwrap();
            let there = run(shell);
            assert!(there.status.success(), "{shell}");
            let said = String::from_utf8_lossy(&there.stdout);
            assert_eq!(said.trim(), "said agent-hold codex", "{shell}");
        }
    }

    #[test]
    fn knows_its_own_entries_and_what_each_is_for() {
        for agent in [Agent::Claude, Agent::Codex] {
            let step = entry(agent, "agent-step", Path::new(PROGRAM));
            assert!(is_ours(&step, "agent-step") && !is_ours(&step, "agent-hold"));
        }
        for other in [
            "cmd /c if exist \"a\" \"a\" agent-step codex",
            "agent-step",
            "",
        ] {
            let other = json!({ "type": "command", "command": other });
            assert!(!is_ours(&other, "agent-step"));
        }
    }

    #[test]
    fn codex_waits_for_a_step_only_at_the_end() {
        let mut handler = json!({});
        limit_codex(&mut handler, false);
        assert_eq!(handler, json!({ "async": true, "timeout": 10 }));
        let mut handler = json!({});
        limit_codex(&mut handler, true);
        assert_eq!(handler, json!({ "timeout": 3 }));
    }
}
