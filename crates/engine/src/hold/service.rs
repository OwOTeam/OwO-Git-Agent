//! The way of a hook to the service and back. First the service shows that it is
//! the one that has made the gate: after a crash, another program could listen
//! there, and it must neither read a line nor decide about one. Everything goes
//! over one connection, so the other side stays the same.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant, SystemTime};

use owo_git_domain::hold::{Held, Verdict};
use serde::{Deserialize, Serialize};

use super::Gate;
use crate::keyed::same;

/// For a connection on the same computer.
const NEARBY: Duration = Duration::from_secs(2);
/// For the first word of the service, which can be busy.
const GREETING: Duration = Duration::from_secs(10);
/// The clock of the program stands still while the computer sleeps.
const LOOK_AT_THE_CLOCK: Duration = Duration::from_secs(2);
/// Bytes. An answer is one sentence.
const LONGEST: usize = 1024 * 1024;

/// What the service says first, and with every answer.
#[derive(Serialize, Deserialize)]
pub struct Proof {
    /// The second key of the gate.
    pub proof: String,
    /// Only with a reserve key, and only while that agent must stop.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// What the service says about a line, and that it is the service.
#[derive(Serialize, Deserialize)]
pub struct Answer {
    #[serde(flatten)]
    pub verdict: Verdict,
    pub proof: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Trouble {
    /// Nobody has shown that they are the service. It is closed, or the time was
    /// over before.
    Nobody,
    Blocked,
    /// The service is there and has the line, but says nothing.
    TooLate,
    /// The service was there and has ended, or says something nobody understands.
    Gone,
}

/// Runs from the start of the hook, so that all steps together end before the
/// agent gives up. The one on the wall counts, too, and whichever is over first.
pub(super) struct Clock {
    running: Instant,
    wall: SystemTime,
    limit: Duration,
}

impl Clock {
    pub fn start(limit: Duration) -> Self {
        Clock {
            running: Instant::now(),
            wall: SystemTime::now(),
            limit,
        }
    }

    /// `None` if the time is over.
    fn left(&self) -> Option<Duration> {
        let slept = self.wall.elapsed().unwrap_or_default();
        let left = self.limit.checked_sub(self.running.elapsed().max(slept));
        left.filter(|left| !left.is_zero())
    }

    /// The same, but this step has only so long.
    fn within(&self, limit: Duration) -> Clock {
        Clock::start(limit.min(self.left().unwrap_or_default()))
    }
}

/// At the reserve line, the answer to the greeting is all that is needed.
/// The service never gets the command for this, even after proving itself.
pub(super) fn reserve_reason(gate: &Gate, clock: &Clock) -> Option<String> {
    let (_, proof) = greet(gate, &clock.within(NEARBY)).ok()?;
    proof.reason.filter(|reason| !reason.is_empty())
}

fn greet(gate: &Gate, clock: &Clock) -> Result<(TcpStream, Proof), Trouble> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, gate.port));
    let service = TcpStream::connect_timeout(&address, NEARBY);
    let mut service = service.map_err(|e| match e.kind() {
        ErrorKind::PermissionDenied
        | ErrorKind::NetworkUnreachable
        | ErrorKind::HostUnreachable => Trouble::Blocked,
        _ => Trouble::Nobody,
    })?;
    let greeting = clock.within(GREETING);
    send(&mut service, &request(gate, "GET", ""), &greeting).map_err(|_| Trouble::Nobody)?;
    let proof: Option<Proof> = hear(&mut service, &greeting)
        .ok()
        .and_then(|body| serde_json::from_slice(&body).ok());
    match proof {
        Some(proof) if same(&proof.proof, &gate.answer) => Ok((service, proof)),
        _ => Err(Trouble::Nobody),
    }
}

pub(super) fn ask(gate: &Gate, held: &Held, clock: &Clock) -> Result<Verdict, Trouble> {
    let (mut service, _) = greet(gate, clock)?;
    let body = serde_json::to_string(held).map_err(|_| Trouble::Gone)?;
    send(&mut service, &request(gate, "POST", &body), clock)?;
    let answer = hear(&mut service, clock)?;
    let answer: Answer = serde_json::from_slice(&answer).map_err(|_| Trouble::Gone)?;
    match same(&answer.proof, &gate.answer) {
        true => Ok(answer.verdict),
        false => Err(Trouble::Gone),
    }
}

fn request(gate: &Gate, method: &str, body: &str) -> String {
    request_to(gate, method, body, "agents/holds")
}

fn request_to(gate: &Gate, method: &str, body: &str, path: &str) -> String {
    let Gate { port, key, .. } = gate;
    let length = body.len();
    let ends = if body.is_empty() {
        "keep-alive"
    } else {
        "close"
    };
    format!(
        "{method} /api/v1/{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\
         Authorization: Bearer {key}\r\nContent-Type: application/json\r\n\
         Content-Length: {length}\r\nConnection: {ends}\r\n\r\n{body}"
    )
}

impl Gate {
    // A public lookup value for GET. It grants no access to the POST.
    pub(crate) fn greeting(&self) -> Gate {
        Gate {
            port: self.port,
            key: crate::keyed::digest(self.key.as_bytes(), &["git greeting"]),
            answer: crate::keyed::digest(self.answer.as_bytes(), &["git proof"]),
        }
    }

    pub fn git_answer(
        &self,
        body: &str,
        limit: Duration,
    ) -> Result<serde_json::Value, &'static str> {
        let clock = Clock::start(limit);
        let (mut service, _) = greet(&self.greeting(), &clock).map_err(|why| match why {
            Trouble::Blocked => {
                "The sandbox or network policy denied access to the local Git approval service."
            }
            _ => "OwO! Git Agent is not running or could not prove its identity.",
        })?;
        let missing = "No verified answer from OwO! Git Agent. Git was not run.";
        let text = request_to(self, "POST", body, "git-wishes");
        send(&mut service, &text, &clock).map_err(|_| missing)?;
        let reply = hear(&mut service, &clock).map_err(|_| missing)?;
        let answer: serde_json::Value = serde_json::from_slice(&reply).map_err(|_| missing)?;
        same(answer["proof"].as_str().ok_or(missing)?, &self.answer)
            .then_some(answer)
            .ok_or(missing)
    }
}

/// How long to wait for the other side before looking at the clock again.
fn pause(clock: &Clock) -> Result<Option<Duration>, Trouble> {
    let left = clock.left().ok_or(Trouble::TooLate)?;
    Ok(Some(left.min(LOOK_AT_THE_CLOCK)))
}

/// Nobody was ready, which is no error yet.
fn is_pause(error: &std::io::Error) -> bool {
    use ErrorKind::{Interrupted, TimedOut, WouldBlock};
    matches!(error.kind(), Interrupted | TimedOut | WouldBlock)
}

fn send(service: &mut TcpStream, text: &str, clock: &Clock) -> Result<(), Trouble> {
    let mut left = text.as_bytes();
    while !left.is_empty() {
        let set = service.set_write_timeout(pause(clock)?);
        set.map_err(|_| Trouble::Gone)?;
        match service.write(left) {
            Ok(0) => return Err(Trouble::Gone),
            Ok(count) => left = &left[count..],
            Err(error) if is_pause(&error) => {}
            Err(_) => return Err(Trouble::Gone),
        }
    }
    Ok(())
}

/// The body of one answer. The other side can also send it letter by letter.
fn hear(service: &mut TcpStream, clock: &Clock) -> Result<Vec<u8>, Trouble> {
    let mut whole = Vec::new();
    let mut part = [0; 4096];
    loop {
        if let Some(body) = body_of(&whole, false)? {
            return Ok(body);
        }
        let set = service.set_read_timeout(pause(clock)?);
        set.map_err(|_| Trouble::Gone)?;
        match service.read(&mut part) {
            Ok(0) => return body_of(&whole, true)?.ok_or(Trouble::Gone),
            Ok(count) => whole.extend_from_slice(&part[..count]),
            Err(error) if is_pause(&error) => {}
            Err(_) => return Err(Trouble::Gone),
        }
        if whole.len() > LONGEST {
            return Err(Trouble::Gone);
        }
    }
}

/// `None` if something is still missing. Without a length, it goes on to the
/// end of the connection.
fn body_of(whole: &[u8], is_over: bool) -> Result<Option<Vec<u8>>, Trouble> {
    let Some(at) = whole.windows(4).position(|four| four == b"\r\n\r\n") else {
        return Ok(None);
    };
    let (head, body) = (String::from_utf8_lossy(&whole[..at]), &whole[at + 4..]);
    if head.split(' ').nth(1) != Some("200") {
        return Err(Trouble::Gone);
    }
    let length = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let is_length = name.eq_ignore_ascii_case("content-length");
        is_length.then(|| value.trim().parse::<usize>().ok())?
    });
    Ok(match length {
        Some(length) => body.get(..length).map(<[u8]>::to_vec),
        None => is_over.then(|| body.to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use owo_git_domain::board::Agent;
    use owo_git_domain::follow::Who;
    use owo_git_domain::git_command::Shell;

    use super::*;

    const PROOF: &str = r#"{"proof":"answer"}"#;

    fn ok(body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{body}")
    }

    /// Asks somebody who says these one after the other, whatever they hear, and
    /// returns that, too.
    #[allow(clippy::unwrap_used)]
    fn asked(limit: Duration, says: &[String], slowly: bool) -> (Result<Verdict, Trouble>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let says = says.to_vec();
        let other = std::thread::spawn(move || {
            let (mut caller, _) = listener.accept().unwrap();
            let mut heard = String::new();
            for one in says {
                let mut part = [0; 4096];
                let count = caller.read(&mut part).unwrap_or(0);
                heard.push_str(&String::from_utf8_lossy(&part[..count]));
                for letter in one.as_bytes().chunks(if slowly { 1 } else { 4096 }) {
                    if caller.write_all(letter).is_err() {
                        return heard;
                    }
                    let rest = Duration::from_millis(if slowly { 20 } else { 0 });
                    std::thread::sleep(rest);
                }
            }
            heard
        });
        let gate = Gate {
            port,
            key: "key".to_owned(),
            answer: "answer".to_owned(),
        };
        let who = Who {
            agent: Agent::Claude,
            talk: "a".to_owned(),
            helper: None,
        };
        let held = Held {
            who,
            folder: "/p".to_owned(),
            line: "git push".to_owned(),
            shell: Shell::Posix,
        };
        let answer = ask(&gate, &held, &Clock::start(limit));
        (answer, other.join().unwrap())
    }

    #[test]
    fn a_stranger_neither_reads_a_line_nor_decides() {
        let long = Duration::from_secs(20);
        for first in [
            ok(r#"{"proof":"other"}"#),
            ok(r#"{"verdict":"go","proof":""}"#),
            ok("{}"),
            PROOF.to_owned(),
            format!("HTTP/1.1 401 No\r\nContent-Length: 18\r\n\r\n{PROOF}"),
            String::new(),
        ] {
            let go = ok(r#"{"verdict":"go","proof":"answer"}"#);
            // Whoever says nothing more goes away.
            let says = [first.clone(), go];
            let count = if first.starts_with("HTTP") { 2 } else { 1 };
            let (answer, heard) = asked(long, &says[..count], false);
            assert_eq!(answer, Err(Trouble::Nobody), "{first}");
            assert!(heard.starts_with("GET ") && !heard.contains("git push"));
        }
    }

    #[test]
    fn once_the_service_is_there_only_its_answer_counts() {
        let long = Duration::from_secs(20);
        let of = |second: String| asked(long, &[ok(PROOF), second], false);
        let (answer, heard) = of(ok(r#"{"verdict":"go","proof":"answer"}"#));
        assert_eq!(answer, Ok(Verdict::Go));
        assert!(heard.contains("git push") && !heard.contains("answer"));
        for second in [
            ok(r#"{"verdict":"go","proof":"x"}"#),
            ok(r#"{"verdict":"perhaps","proof":"answer"}"#),
            "HTTP/1.1 500 Oh\r\n\r\n".to_owned(),
            "HTTP/1.1 200 OK\r\nContent-Length: 90\r\n\r\n{".to_owned(),
            String::new(),
        ] {
            assert_eq!(of(second.clone()).0, Err(Trouble::Gone), "{second}");
        }
        // Without a length, up to the end of the connection.
        let bare = "HTTP/1.1 200 OK\r\n\r\n{\"verdict\":\"free\",\"proof\":\"answer\"}";
        assert_eq!(of(bare.to_owned()).0, Ok(Verdict::Free));
    }

    #[test]
    fn all_steps_together_have_one_end() {
        let short = Duration::from_millis(400);
        // Each letter alone would be in time.
        let start = Instant::now();
        let slow = asked(short, &[ok(PROOF)], true).0;
        assert_eq!(slow, Err(Trouble::Nobody));
        let long = Duration::from_millis(1_800);
        let slow = asked(long, &[ok(PROOF), ok(&" ".repeat(900))], true).0;
        assert_eq!(slow, Err(Trouble::TooLate));
        assert!(start.elapsed() < Duration::from_secs(9));
        let over = Clock::start(Duration::ZERO);
        assert!(over.left().is_none() && over.within(GREETING).left().is_none());
        // The computer has slept.
        let slept = Clock {
            wall: SystemTime::now() - Duration::from_secs(700),
            ..Clock::start(Duration::from_secs(640))
        };
        assert!(slept.left().is_none());
    }
}
