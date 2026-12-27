//! Which versions of the agents can be followed. Older ones do not say when the
//! user breaks a turn off, so it would look as if they worked on.

use crate::board::Agent;

type Version = (u64, u64, u64);

/// The first with `Interrupt` (checked on 2026-12-25). On Windows, Codex must
/// also hide the window of a hook and go on without waiting for it, which was
/// checked in the source of this one (2026-12-27).
fn first(agent: Agent, on_windows: bool) -> Version {
    match agent {
        Agent::Claude => (2, 1, 335),
        Agent::Codex if on_windows => (0, 180, 0),
        Agent::Codex => (0, 150, 0),
    }
}

/// The oldest version that can be followed, for people.
pub fn oldest(agent: Agent) -> String {
    let (major, minor, patch) = first(agent, cfg!(windows));
    format!("{major}.{minor}.{patch}")
}

/// Since then, the records of Codex have a line for every command that is over.
/// Before, a script only said what was meant to run (checked on 2026-12-27).
const COMMANDS: Version = (0, 162, 0);

/// `false` as well if the version is not known.
pub fn records_commands(codex: &str) -> bool {
    let version = version_in(codex).and_then(|version| read(&version));
    version.is_some_and(|version| version >= COMMANDS)
}

/// Agents print other words around it, such as `codex-cli 0.180.0`. What follows
/// the numbers of a test version does not count.
pub fn version_in(said: &str) -> Option<String> {
    let is_other = |letter: char| !letter.is_ascii_digit() && letter != '.';
    let mut words = said.split(is_other);
    let found = words.find_map(read)?;
    Some(format!("{}.{}.{}", found.0, found.1, found.2))
}

/// `false` as well if the version is not known: what an older one does with
/// settings that it does not understand is not known either.
pub fn is_new_enough(agent: Agent, version: &str) -> bool {
    read(version).is_some_and(|version| version >= first(agent, cfg!(windows)))
}

fn read(word: &str) -> Option<Version> {
    let mut parts = word.split('.').map(|part| part.parse().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}
