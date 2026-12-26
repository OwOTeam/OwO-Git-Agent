//! What the program of a hook does at each step of an agent: it reads the
//! message, drops all words, and says the step to the service. It never prints
//! anything and never fails, because the agent would show both to the user.
//!
//! The agent may wait for it, so nothing is prepared here that is not needed.

use std::ffi::OsString;
use std::io::{Read, Write, copy, sink};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::Step;

use super::entry::{VERB, name_of};
use super::{Ear, step};
use crate::store::Home;

/// The longest the agent has to wait for a service that does not answer.
const PATIENCE: Duration = Duration::from_millis(200);
/// Bytes. A message holds whole files. Longer ones are no messages of a hook.
const LONGEST: u64 = 64 * 1024 * 1024;

/// Does the whole work if the program was called by a hook, and returns whether
/// it was. Then there is nothing else to do, whatever became of the step.
pub fn answer_hook(options: &[OsString]) -> bool {
    if options.first().is_none_or(|verb| verb != VERB) {
        return false;
    }
    let mut message = std::io::stdin().lock();
    if let (Some(agent), Ok(home)) = (agent_named(options.get(1)), Home::locate()) {
        let _ = tell(agent, &home, &mut message);
    }
    // The agent must not write into a closed pipe.
    let _ = copy(&mut message, &mut sink());
    true
}

/// The agent whose hook has called the program.
pub(crate) fn agent_named(name: Option<&OsString>) -> Option<Agent> {
    let mut agents = [Agent::Claude, Agent::Codex].into_iter();
    agents.find(|agent| name.is_some_and(|name| name == name_of(*agent)))
}

/// `None` if nobody listens, or if there is nothing to say.
fn tell(agent: Agent, home: &Home, message: &mut impl Read) -> Option<()> {
    let at = now();
    let ear = Ear::find(home)?;
    let mut bytes = Vec::new();
    message.take(LONGEST).read_to_end(&mut bytes).ok()?;
    // One patch can name thousands of files.
    let step = step(agent, &bytes, at)?.checked(at)?;
    say(&ear, &step).ok()
}

fn say(ear: &Ear, step: &Step) -> std::io::Result<()> {
    let end = Instant::now() + PATIENCE;
    let left = || {
        end.saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1))
    };
    let body = serde_json::to_string(step)?;
    let request = format!(
        "POST /api/v1/agents/steps HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        ear.port,
        ear.key,
        body.len(),
    );
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, ear.port));
    let mut service = TcpStream::connect_timeout(&address, left())?;
    service.set_write_timeout(Some(left()))?;
    service.write_all(request.as_bytes())?;
    service.set_read_timeout(Some(left()))?;
    // What it answers does not matter, only that it has taken the step.
    service.read_exact(&mut [0])
}

/// Milliseconds since 1970.
pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}
