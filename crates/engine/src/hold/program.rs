//! What the program of the hook does before an agent runs a line: if something
//! in it changes a project in which the user wants to be asked, it waits for
//! the answer.
//!
//! It must never stand in the way by mistake. It says "no" only if the user
//! does, or if nobody answers in time. In every other case it says nothing, and
//! the agent goes on as if there were no hook.

use std::ffi::OsString;
use std::io::{ErrorKind, Read, Write, copy, sink};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant, SystemTime};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::Who;
use owo_git_domain::hold::{Held, LAST_WORD, Verdict, shell_of};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Gate, changes, missed};
use crate::follow::{HOLD, agent_named};
use crate::keyed::same;
use crate::store::Home;

/// For taking the line. The service runs on the same computer.
const NEARBY: Duration = Duration::from_secs(2);
/// The clock of the program stands still while the computer sleeps.
const LOOK_AT_THE_CLOCK: Duration = Duration::from_secs(2);
/// Bytes. A message holds the whole line. Longer ones are no messages of a hook.
const LONGEST: u64 = 64 * 1024 * 1024;
/// Set for everything that was started from this program, which asks there by
/// itself already.
const TASK: &str = "OWO_GIT_AGENT_TASK_URL";
/// For the agent, if not even the service has said that the time is over.
const TOO_LATE: &str = "OwO! Git Agent has asked the user, but nobody answered in time. \
    Nothing was done. Tell the user what you wanted to do.";

/// Whatever has no place in here is passed over while reading.
#[derive(Deserialize)]
struct Event {
    hook_event_name: String,
    session_id: String,
    cwd: String,
    agent_id: Option<String>,
    tool_name: String,
    tool_input: Input,
}

#[derive(Deserialize)]
struct Input {
    command: String,
}

/// What the service says, and that it is the service.
#[derive(Serialize, Deserialize)]
pub struct Answer {
    #[serde(flatten)]
    pub verdict: Verdict,
    /// The second key of the gate.
    pub proof: String,
}

enum Trouble {
    /// The service is there, but says nothing.
    TooLate,
    /// It is not there, has gone, or does not know what to do.
    Broken,
}

impl From<std::io::Error> for Trouble {
    fn from(_: std::io::Error) -> Self {
        Trouble::Broken
    }
}

/// Does the whole work if the program was called by this hook, and returns
/// whether it was.
pub fn answer_hold(options: &[OsString]) -> bool {
    if options.first().is_none_or(|verb| verb != HOLD) {
        return false;
    }
    let mut message = std::io::stdin().lock();
    if std::env::var_os(TASK).is_none()
        && let (Some(agent), Ok(home)) = (agent_named(options.get(1)), Home::locate())
        && missed::is_wanted(&home)
    {
        let mut bytes = Vec::new();
        let read = (&mut message).take(LONGEST).read_to_end(&mut bytes);
        if let Some(said) = read.ok().and_then(|_| decide(agent, &home, &bytes)) {
            let _ = std::io::stdout().write_all(said.as_bytes());
        }
    }
    // The agent must not write into a closed pipe.
    let _ = copy(&mut message, &mut sink());
    true
}

/// What the agent reads. `None` lets it go on by its own rules.
fn decide(agent: Agent, home: &Home, message: &[u8]) -> Option<String> {
    // Most lines have nothing to do with Git.
    if !message.windows(3).any(|letters| letters == b"git") {
        return None;
    }
    let event: Event = serde_json::from_slice(message).ok()?;
    if event.hook_event_name != "PreToolUse" {
        return None;
    }
    let held = Held {
        who: Who {
            agent,
            talk: event.session_id,
            helper: event.agent_id,
        },
        folder: event.cwd,
        line: event.tool_input.command,
        shell: shell_of(&event.tool_name)?,
    };
    let (changes, is_plain) = changes(&held);
    if changes.is_empty() {
        return None;
    }
    let answer = Gate::find(home).map_or(Err(Trouble::Broken), |gate| ask(&gate, &held));
    match answer {
        Ok(Verdict::Free) => None,
        // Its own question would be about the same line. But a yes is only for
        // Git: with anything else in the line, the agent still has to ask.
        Ok(Verdict::Go) => (is_plain && agent == Agent::Claude).then(|| said("allow", None)),
        Ok(Verdict::No { reason }) => Some(said("deny", Some(&reason))),
        Err(Trouble::TooLate) => Some(said("deny", Some(TOO_LATE))),
        Err(Trouble::Broken) => {
            missed::note(home, &held);
            None
        }
    }
}

/// Both agents understand the "no". Codex takes a yes only together with another
/// command, so it gets none.
fn said(decision: &str, reason: Option<&str>) -> String {
    let mut output = json!({ "hookEventName": "PreToolUse", "permissionDecision": decision });
    if let Some(reason) = reason {
        output["permissionDecisionReason"] = json!(reason);
    }
    json!({ "hookSpecificOutput": output }).to_string()
}

fn ask(gate: &Gate, held: &Held) -> Result<Verdict, Trouble> {
    let body = serde_json::to_string(held).map_err(|_| Trouble::Broken)?;
    let request = format!(
        "POST /api/v1/agents/holds HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        gate.port,
        gate.key,
        body.len(),
    );
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, gate.port));
    let mut service = TcpStream::connect_timeout(&address, NEARBY)?;
    service.set_write_timeout(Some(NEARBY))?;
    service.write_all(request.as_bytes())?;
    service.set_read_timeout(Some(LOOK_AT_THE_CLOCK))?;
    let whole = read_until(&mut service, Duration::from_secs(LAST_WORD))?;
    let answer = answer_in(&whole).ok_or(Trouble::Broken)?;
    match same(&answer.proof, &gate.answer) {
        true => Ok(answer.verdict),
        false => Err(Trouble::Broken),
    }
}

/// Everything until the other side ends, but not longer than `patience`.
fn read_until(service: &mut impl Read, patience: Duration) -> Result<Vec<u8>, Trouble> {
    let (start, clock) = (Instant::now(), SystemTime::now());
    let mut whole = Vec::new();
    let mut part = [0; 4096];
    loop {
        match service.read(&mut part) {
            Ok(0) => return Ok(whole),
            Ok(count) => whole.extend_from_slice(&part[..count]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                let slept = clock.elapsed().unwrap_or_default();
                if start.elapsed().max(slept) >= patience {
                    return Err(Trouble::TooLate);
                }
            }
            Err(_) => return Err(Trouble::Broken),
        }
    }
}

fn answer_in(whole: &[u8]) -> Option<Answer> {
    let text = std::str::from_utf8(whole).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status = head.split(' ').nth(1)?;
    (status == "200").then(|| serde_json::from_str(body).ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Says nothing each time it is asked.
    struct Silent;

    impl Read for Silent {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(ErrorKind::WouldBlock.into())
        }
    }

    #[test]
    fn silence_is_a_no_only_after_the_whole_time() {
        let found = read_until(&mut Silent, Duration::ZERO);
        assert!(matches!(found, Err(Trouble::TooLate)));
        // The other side has gone.
        let whole = read_until(&mut &b"HTTP/1.1 200"[..], Duration::ZERO);
        assert!(whole.is_ok_and(|whole| answer_in(&whole).is_none()));
    }

    #[test]
    fn reads_only_what_the_service_says() {
        let of = |status: &str, body: &str| {
            let whole = format!("HTTP/1.1 {status}\r\nA: b\r\n\r\n{body}");
            answer_in(whole.as_bytes()).map(|answer| (answer.verdict, answer.proof))
        };
        let no = Verdict::No {
            reason: "a\n\"b\"".to_owned(),
        };
        let answer = Answer {
            verdict: no.clone(),
            proof: "x".to_owned(),
        };
        let body = serde_json::to_string(&answer).unwrap();
        assert_eq!(of("200 OK", &body), Some((no, "x".to_owned())));
        assert_eq!(of("401 Unauthorized", &body), None);
        assert_eq!(of("200 OK", r#"{"verdict":"go"}"#), None);
        assert_eq!(of("200 OK", ""), None);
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
