//! What ran without a question. The programs of the hooks write it, one line
//! each, also when the service is not there. The next window shows it.

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::board::Agent;
use owo_git_domain::git_command::Operation;
use owo_git_domain::hold::{Held, Missed};
use serde::Deserialize;

use super::{HELD, Spot, around, changes, spot};
use crate::error::{EngineError, Result};
use crate::store::{Home, Registry, read_json};

const FILE: &str = "missed-commands.jsonl";
/// Bytes. Nobody reads hundreds of lines, and the file must not grow for ever.
const MOST: u64 = 64 * 1024;

/// Up to when the user has seen them, in seconds since 1970.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    pub until: i64,
}

/// Only what is needed of the file with the consents.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Consent {
    projects: BTreeSet<String>,
}

/// Whether the user wants to be asked anywhere. Read at each command, so it
/// comes before everything else. If the file is there and nobody can read it,
/// the service still knows.
pub(super) fn is_wanted(home: &Home) -> bool {
    consent(home).is_none_or(|consent| !consent.projects.is_empty())
}

/// `None` if it cannot be read.
fn consent(home: &Home) -> Option<Consent> {
    let consent = read_json(&home.config.join(HELD)).ok()?;
    Some(consent.unwrap_or_default())
}

/// Notes a line that runs now, for each project in it in which the user wants to
/// be asked. Nothing depends on whether that works.
pub(super) fn note(home: &Home, held: &Held) {
    let consent = consent(home);
    let registry = Registry::load(home.data.join("projects.json")).ok();
    let mut repos = registry
        .as_ref()
        .map_or(Vec::new(), |all| all.all().to_vec());
    // Rather one too many than one that nobody hears of.
    repos.retain(|repo| {
        consent
            .as_ref()
            .is_none_or(|all| all.projects.contains(&repo.id))
    });
    let start = Path::new(&held.folder);
    let mut found: Vec<Missed> = Vec::new();
    for change in changes(held).0 {
        let spot = spot(start, &change.command);
        let project = match &spot {
            Spot::Missing | Spot::Unknown => around(start).project(&repos),
            spot => spot.project(&repos),
        };
        let project = project.map(|(repo, _)| repo.id);
        let is_known = registry.is_some() && !matches!(spot, Spot::Unknown);
        if project.is_none() && is_known {
            continue;
        }
        let known = found.iter().position(|missed| missed.project == project);
        let at = known.unwrap_or_else(|| {
            found.push(new(held.who.agent, project));
            found.len() - 1
        });
        if !found[at].operations.contains(&change.operation) {
            found[at].operations.push(change.operation);
        }
    }
    for missed in &found {
        let _ = add(&file(home), missed);
    }
}

/// Notes commands of which nobody knows where they ran.
pub(crate) fn note_lost(home: &Home, agent: Agent, operations: Vec<Operation>) {
    let missed = Missed {
        operations,
        ..new(agent, None)
    };
    let _ = add(&file(home), &missed);
}

fn new(agent: Agent, project: Option<String>) -> Missed {
    Missed {
        at: now(),
        agent,
        project,
        operations: Vec::new(),
        full: false,
    }
}

fn file(home: &Home) -> PathBuf {
    home.data.join(FILE)
}

/// In one piece, because several programs can write at the same time.
fn add(file: &Path, missed: &Missed) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut open = options.open(file)?;
    let mut line = serde_json::to_string(missed)?;
    if open.metadata()?.len() > MOST {
        let text = std::fs::read_to_string(file)?;
        if read(&text).last().is_some_and(|last| last.full) {
            return Ok(());
        }
        let last = Missed {
            full: true,
            operations: Vec::new(),
            project: None,
            ..missed.clone()
        };
        line = serde_json::to_string(&last)?;
    }
    open.write_all(format!("{line}\n").as_bytes())
}

/// The latest first. What cannot be read is passed over.
pub fn missed(home: &Home) -> Vec<Missed> {
    let text = std::fs::read_to_string(file(home)).unwrap_or_default();
    let mut all = read(&text);
    all.reverse();
    all
}

fn read(text: &str) -> Vec<Missed> {
    let lines = text.lines();
    lines
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// The user has seen them. What came in the meantime stays.
pub fn forget(home: &Home, seen: Seen) -> Result<()> {
    let (file, old) = (file(home), home.data.join("missed-commands.old"));
    // Whoever writes now makes a new file.
    match std::fs::rename(&file, &old) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        done => done?,
    }
    let text = std::fs::read_to_string(&old)?;
    for missed in read(&text).iter().filter(|missed| missed.at > seen.until) {
        add(&file, missed).map_err(EngineError::from)?;
    }
    std::fs::remove_file(&old)?;
    Ok(())
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use owo_git_domain::board::Agent;
    use owo_git_domain::git_command::Operation;

    use super::*;

    #[test]
    fn what_was_seen_goes_and_what_came_later_stays() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        assert!(missed(&home).is_empty());
        forget(&home, Seen { until: 9 }).unwrap();
        for at in 1..=3 {
            let missed = Missed {
                at,
                operations: vec![Operation::Push],
                ..new(Agent::Claude, Some("shop".to_owned()))
            };
            add(&file(&home), &missed).unwrap();
        }
        let times = || -> Vec<i64> { missed(&home).iter().map(|one| one.at).collect() };
        assert_eq!(times(), [3, 2, 1]);
        std::fs::write(folder.path().join("missed-commands.old"), "x").unwrap();
        forget(&home, Seen { until: 2 }).unwrap();
        assert_eq!(times(), [3]);
        // Half a line, after a crash.
        let text = std::fs::read_to_string(file(&home)).unwrap();
        std::fs::write(file(&home), format!("{{\"at\":\n{text}")).unwrap();
        assert_eq!(times(), [3]);
        forget(&home, Seen { until: 3 }).unwrap();
        assert!(times().is_empty() && !file(&home).exists());
    }

    #[test]
    fn a_full_list_says_so_once() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        let missed_one = || new(Agent::Codex, Some("shop".to_owned()));
        add(&file(&home), &missed_one()).unwrap();
        let mut text = std::fs::read(file(&home)).unwrap();
        text.resize(MOST as usize + 1, b'\n');
        std::fs::write(file(&home), text).unwrap();
        for _ in 0..3 {
            add(&file(&home), &missed_one()).unwrap();
        }
        let all = missed(&home);
        let full: Vec<bool> = all.iter().map(|one| one.full).collect();
        assert_eq!(full, [true, false]);
        assert!(all[0].project.is_none());
        // The next ones have room again.
        forget(&home, Seen { until: now() + 1 }).unwrap();
        add(&file(&home), &missed_one()).unwrap();
        assert!(missed(&home).iter().all(|one| !one.full));
    }

    #[test]
    fn consents_that_nobody_can_read_count_as_some() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        assert!(!is_wanted(&home));
        std::fs::write(home.config.join(HELD), "{").unwrap();
        assert!(is_wanted(&home));
    }
}
