//! Before an agent runs a line, check the reserve, then ask about any Git
//! changes in a project where the user wants that.
//!
//! It must never stand in the way by mistake. As long as nobody has shown that
//! the service is there, it says nothing: the agent goes on as if there were no
//! hook. A missed Git question is written down. Once the service has proved
//! itself for a Git question, the line runs only after an answer.

use std::ffi::OsString;
use std::io::{Read, Write, copy, sink};
use std::panic::catch_unwind;
use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::follow::Who;
use owo_git_domain::git_command::reserve_targets;
use owo_git_domain::hold::{Held, LAST_WORD, Verdict, shell_of};
use serde_json::{Value, json};

use super::ReserveGates;
use super::service::{Clock, Trouble, ask};
use super::{Gate, changes, missed};
use crate::follow::{HOLD, agent_named};
use crate::store::Home;

/// Bytes. A message holds the whole line. Longer ones are no messages of a hook.
const LONGEST: u64 = 64 * 1024 * 1024;
/// A task with the Git stand-in asks for previews itself already.
const TASK: &str = "OWO_GIT_AGENT_TASK_URL";
/// For the agent, if not even the service has said that the time is over.
const TOO_LATE: &str = "OwO! Git Agent has asked the user, but nobody answered in time. \
    Nothing was done. Tell the user what you wanted to do.";
/// For the agent. The next time, nobody is there, and the line runs.
const GONE: &str = "OwO! Git Agent was there, but has ended before the user could decide. \
    Nothing was done. You may run the same command again.";

/// Does the whole work if the program was called by this hook, and returns
/// whether it was.
pub fn answer_hold(options: &[OsString]) -> bool {
    if options.first().is_none_or(|verb| verb != HOLD) {
        return false;
    }
    let clock = Clock::start(Duration::from_secs(LAST_WORD));
    // The words of a crash can hold a part of the line.
    std::panic::set_hook(Box::new(|_| {}));
    let mut message = std::io::stdin().lock();
    let git_stand_in = std::env::var_os(TASK).is_some();
    if let (Some(agent), Ok(home)) = (agent_named(options.get(1)), Home::locate())
        && let Some(said) = decide(
            agent,
            &home,
            &mut message,
            &clock,
            git_stand_in || std::env::var_os(super::TASK_TURN).is_some(),
            git_stand_in,
        )
    {
        let _ = std::io::stdout().write_all(said.as_bytes());
    }
    // The agent must not write into a closed pipe.
    let _ = copy(&mut message, &mut sink());
    true
}

/// What the agent reads. `None` lets it go on by its own rules.
fn decide(
    agent: Agent,
    home: &Home,
    input: impl Read,
    clock: &Clock,
    task: bool,
    git_stand_in: bool,
) -> Option<String> {
    let reserve = ReserveGates::find(home);
    let asks_git = !git_stand_in && missed::is_wanted(home);
    if reserve.is_none() && !asks_git {
        return None;
    }
    let mut message = Vec::new();
    // What came until then may be enough to ask about.
    let _ = input.take(LONGEST).read_to_end(&mut message);
    // Most lines have nothing to do with Git.
    let is_git = |letters: &[u8]| letters.eq_ignore_ascii_case(b"git");
    let may_ask = asks_git && message.windows(3).any(is_git);
    if reserve.is_none() && !may_ask {
        return None;
    }
    let held = read(agent, &message)?;
    if let Some(signs) = reserve
        && let Some(reason) = reserve_denial(&held, task, &signs, |sign| sign.reason(clock))
    {
        // Codex would run the command on seeing `continue: false` here.
        return Some(said("deny", Some(&reason)));
    }
    // An exception for finishing is never an approval to use Git.
    if !may_ask {
        return None;
    }
    let (held, changes, is_plain) = match catch_unwind(|| changes(&held)) {
        Ok((changes, is_plain)) => (held, changes, is_plain),
        // It has crashed over this line. The service would, too.
        Err(_) => {
            let held = Held::unread(held.who, held.folder, &held.line);
            let changes = changes(&held).0;
            (held, changes, false)
        }
    };
    if changes.is_empty() {
        return None;
    }
    let answer = Gate::find(home).map_or(Err(Trouble::Nobody), |gate| ask(&gate, &held, clock));
    match answer {
        Ok(Verdict::Free | Verdict::Partly) => None,
        // Its own question would be about the same line. But a yes is only for
        // Git: with anything else in the line, the agent still has to ask.
        Ok(Verdict::Go) => (is_plain && agent == Agent::Claude).then(|| said("allow", None)),
        Ok(Verdict::No { reason }) => Some(said("deny", Some(&reason))),
        Err(Trouble::TooLate) => Some(said("deny", Some(TOO_LATE))),
        Err(Trouble::Gone) => Some(said("deny", Some(GONE))),
        Err(Trouble::Nobody | Trouble::Blocked) => {
            missed::note(home, &held);
            None
        }
    }
}

/// The service only hears from a hook for a subscription named by both the
/// command and a current sign. No arguments or session details leave the hook.
fn reserve_denial(
    held: &Held,
    task: bool,
    signs: &ReserveGates,
    confirm: impl Fn(&super::reserve::Sign) -> Option<String>,
) -> Option<String> {
    let caller = (!task).then(|| held.who.agent.into());
    let targets = catch_unwind(|| reserve_targets(&held.line, held.shell, caller))
        .unwrap_or_else(|_| caller.into_iter().collect());
    targets
        .into_iter()
        .filter_map(|target| signs.sign(target))
        .find_map(confirm)
}

/// `None` if it is about something else than a line for a shell. Whatever is
/// not as it should be is asked about.
fn read(agent: Agent, message: &[u8]) -> Option<Held> {
    let who = |talk: &Value, helper: &Value| Who {
        agent,
        talk: talk.as_str().unwrap_or_default().to_owned(),
        helper: helper.as_str().map(str::to_owned),
    };
    // The agent starts the hook where it is itself.
    let here = || {
        let here = std::env::current_dir().unwrap_or_default();
        here.to_string_lossy().into_owned()
    };
    let unread = || {
        let text = String::from_utf8_lossy(message);
        Some(Held::unread(who(&Value::Null, &Value::Null), here(), &text))
    };
    let Ok(event) = serde_json::from_slice::<Value>(message) else {
        return unread();
    };
    let words = (
        event["hook_event_name"].as_str(),
        event["tool_name"].as_str(),
        event["tool_input"]["command"].as_str(),
    );
    let shell_of = |tool: &str| shell_of(agent, tool, cfg!(windows));
    match words {
        (Some(name), _, _) if name != "PreToolUse" => None,
        (Some(_), Some(tool), _) if shell_of(tool).is_none() => None,
        (Some(_), Some(tool), Some(line)) => Some(Held {
            who: who(&event["session_id"], &event["agent_id"]),
            folder: event["cwd"].as_str().map_or_else(here, str::to_owned),
            line: line.to_owned(),
            shell: shell_of(tool)?,
        }),
        _ => unread(),
    }
}

/// Both agents understand the "no". Codex takes a yes only together with another
/// command, so it gets none.
fn said(decision: &str, reason: Option<&str>) -> String {
    let mut output = json!({ "hookEventName": "PreToolUse", "permissionDecision": decision });
    if let Some(reason) = reason {
        output["permissionDecisionReason"] = json!(reason);
    }
    plain(&json!({ "hookSpecificOutput": output }).to_string())
}

/// The same JSON with nothing but ASCII. On Windows, a shell between the program
/// and the agent could read the reason of the user in another encoding.
fn plain(json: &str) -> String {
    let mut plain = String::with_capacity(json.len());
    let mut units = [0; 2];
    for letter in json.chars() {
        if letter.is_ascii() {
            plain.push(letter);
            continue;
        }
        for unit in letter.encode_utf16(&mut units) {
            plain.push_str(&format!("\\u{unit:04x}"));
        }
    }
    plain
}

#[cfg(test)]
mod reserve_tests;

#[cfg(test)]
mod tests {
    use owo_git_domain::git_command::Shell;

    use super::*;

    #[test]
    fn a_reason_in_any_language_arrives() {
        let reason = "说明用英文 – für später 🙂 \"\\";
        let said = said("deny", Some(reason));
        assert!(said.is_ascii());
        let read: Value = serde_json::from_str(&said).unwrap();
        let output = &read["hookSpecificOutput"];
        assert_eq!(output["permissionDecisionReason"], reason);
    }

    #[test]
    fn what_cannot_be_read_is_asked_about() {
        let of = |message: &str| read(Agent::Claude, message.as_bytes());
        let whole = r#"{"hook_event_name":"PreToolUse","session_id":"a","cwd":"/p",
            "tool_name":"Bash","tool_input":{"command":"git push"}}"#;
        let held = of(whole).unwrap();
        assert_eq!((&held.line[..], &held.folder[..]), ("git push", "/p"));
        assert_eq!((held.shell, &held.who.talk[..]), (Shell::Posix, "a"));
        // It is about something else.
        assert!(of(&whole.replace("PreToolUse", "PostToolUse")).is_none());
        assert!(of(&whole.replace("Bash", "Write")).is_none());
        for broken in [
            &whole[..90],
            &whole.replace("command", "commands"),
            &whole.replace("\"git push\"", "[\"git\", \"push\"]"),
            &whole.replace("hook_event_name", "event"),
            &whole.replace("git push", r"git push \ud83d"),
        ] {
            let held = of(broken).unwrap();
            assert_eq!(held.shell, Shell::Unknown, "{broken}");
            assert!(broken.starts_with(&held.line) && !changes(&held).0.is_empty());
        }
        // The rest is not needed for a question.
        let little = r#"{"hook_event_name":"PreToolUse","tool_name":"Bash",
            "tool_input":{"command":"git push"}}"#;
        let held = of(little).unwrap();
        assert!(held.shell == Shell::Posix && !held.folder.is_empty());
    }

    #[test]
    fn says_it_the_way_both_agents_read_it() {
        assert_eq!(
            said("deny", Some("say \"why\"")),
            r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"say \"why\""}}"#
        );
        assert!(!said("allow", None).contains("Reason"));
    }
}
