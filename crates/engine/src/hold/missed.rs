//! What ran without a question. The programs of the hooks write it, one line
//! each, also when the service is not there. The next window shows it.

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::hold::{Held, Missed};
use serde::Deserialize;

use super::{HELD, changes, folder, storage_around};
use crate::error::{EngineError, Result};
use crate::git::shared_storage;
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
/// comes before everything else.
pub(super) fn is_wanted(home: &Home) -> bool {
    !consent(home).projects.is_empty()
}

fn consent(home: &Home) -> Consent {
    let consent = read_json(&home.config.join(HELD)).ok().flatten();
    consent.unwrap_or_default()
}

/// Notes a line that runs now, if it is about a project in which the user wants
/// to be asked. Nothing depends on whether that works.
pub(super) fn note(home: &Home, held: &Held) -> Option<()> {
    let wanted = consent(home).projects;
    let repos = Registry::load(home.data.join("projects.json")).ok()?;
    let start = Path::new(&held.folder);
    let mut found: Option<Missed> = None;
    for change in changes(held).0 {
        let place = change.command.args.iter().skip_while(|word| *word != "-C");
        let place = place.take(2).nth(1).map_or("", String::as_str);
        let Some(storage) = storage_around(&folder(start, &change.command).join(place)) else {
            continue;
        };
        let is_it = |path: &str| shared_storage(Path::new(path)).as_ref() == Some(&storage);
        let mut projects = repos.all().iter().filter(|repo| wanted.contains(&repo.id));
        let Some(repo) = projects.find(|repo| is_it(&repo.path)) else {
            continue;
        };
        let missed = found.get_or_insert_with(|| Missed {
            at: now(),
            agent: held.who.agent,
            project: repo.id.clone(),
            operations: Vec::new(),
        });
        if missed.project == repo.id && !missed.operations.contains(&change.operation) {
            missed.operations.push(change.operation);
        }
    }
    add(&file(home), &found?).ok()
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
    if open.metadata()?.len() > MOST {
        return Ok(());
    }
    let line = serde_json::to_string(missed)?;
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
                agent: Agent::Claude,
                project: "shop".to_owned(),
                operations: vec![Operation::Push],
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
    fn the_file_does_not_grow_for_ever() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        std::fs::write(&file, vec![b'\n'; MOST as usize + 1]).unwrap();
        let missed = Missed {
            at: 1,
            agent: Agent::Codex,
            project: "shop".to_owned(),
            operations: Vec::new(),
        };
        add(&file, &missed).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().len(), MOST + 1);
    }
}
