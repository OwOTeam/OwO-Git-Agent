//! Submodules: other repositories inside a project, each at one commit that the
//! project notes. What `.gitmodules` says comes from whoever wrote the project,
//! so no name, folder or address in it is trusted.

mod address;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::git_folder::leads_there;

pub use address::{Address, PROTOCOLS, is_same, read_address, resolve};

/// One entry of `.gitmodules`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    pub name: String,
    pub path: String,
    pub url: Option<String>,
    /// What to follow on the server. A dot stands for the branch of the project.
    pub branch: Option<String>,
}

/// One entry of the index. In a conflict there is no single commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    pub path: String,
    pub commit: Option<String>,
}

/// Why a submodule is not downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// Git notes it, but `.gitmodules` does not say where it comes from.
    NoAddress,
    /// The address is relative to a remote, and there is none.
    NoRemote,
    /// It would start a program.
    Program,
    /// A folder of this computer.
    Local,
    /// Not one of the kinds of address that are allowed.
    Kind,
    /// No host or no path is left.
    Incomplete,
    /// Its name, its folder or the address could trick Git or the user.
    Odd,
    /// Something else is in its folder.
    Taken,
    /// Everybody who gets the project could read it.
    Password,
}

/// Where a submodule is, compared with the commit that the project notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Standing {
    /// Its folder is empty.
    Missing,
    Same,
    Older {
        by: u32,
    },
    Newer {
        by: u32,
    },
    /// Both have commits that the other one lacks.
    Apart {
        missing: u32,
        extra: u32,
    },
    /// The noted commit is not on this computer, so nobody can tell.
    Unknown,
    Conflict,
}

impl Standing {
    /// `missing` are commits that only the noted one has, `extra` those that
    /// only the open one has.
    pub fn of(missing: u32, extra: u32) -> Self {
        match (missing, extra) {
            (0, 0) => Standing::Same,
            (by, 0) => Standing::Older { by },
            (0, by) => Standing::Newer { by },
            (missing, extra) => Standing::Apart { missing, extra },
        }
    }

    /// Going there would take back commits that are noted now.
    pub fn loses_commits(self) -> bool {
        !matches!(self, Standing::Same | Standing::Newer { .. })
    }
}

/// Reads `git config -z --file .gitmodules --get-regexp ^submodule\.`.
pub fn parse_declared(output: &[u8]) -> Vec<Declared> {
    let text = String::from_utf8_lossy(output);
    let mut all: Vec<Declared> = Vec::new();
    for record in text.split('\0') {
        let (key, value) = record.split_once('\n').unwrap_or((record, ""));
        let Some((name, field)) = key
            .strip_prefix("submodule.")
            .and_then(|rest| rest.rsplit_once('.'))
        else {
            continue;
        };
        let at = all.iter().position(|one| one.name == name);
        let at = at.unwrap_or_else(|| {
            all.push(Declared {
                name: name.to_owned(),
                ..Declared::default()
            });
            all.len() - 1
        });
        // Git takes the last one, too.
        match field {
            "path" => all[at].path = value.to_owned(),
            "url" => all[at].url = Some(value.to_owned()),
            "branch" => all[at].branch = Some(value.to_owned()),
            _ => {}
        }
    }
    all
}

/// Reads `git ls-files --stage -z`: only the submodules.
pub fn parse_noted(output: &[u8]) -> Vec<Noted> {
    let text = String::from_utf8_lossy(output);
    let mut all: Vec<Noted> = Vec::new();
    for record in text.split('\0') {
        let Some((facts, path)) = record.split_once('\t') else {
            continue;
        };
        let mut facts = facts.split(' ');
        let (Some("160000"), Some(commit), Some(stage)) =
            (facts.next(), facts.next(), facts.next())
        else {
            continue;
        };
        // In a conflict, there is one entry for each side.
        if all.last().is_some_and(|last| last.path == path) {
            continue;
        }
        all.push(Noted {
            path: path.to_owned(),
            commit: (stage == "0").then(|| commit.to_owned()),
        });
    }
    all
}

/// Reads `git config -z --get-regexp ^submodule\..*\.url$`: by name.
pub fn parse_agreed(output: &[u8]) -> HashMap<String, String> {
    let declared = parse_declared(output).into_iter();
    declared
        .filter_map(|one| Some((one.name, one.url?)))
        .collect()
}

/// A submodule that the project notes at another commit than before. `None`
/// means that there was none, or that there is none any more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub path: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Reads `git diff --raw --no-abbrev -z` without renames, or the same from
/// `git log`: only the submodules.
pub fn parse_steps(output: &[u8]) -> Vec<Step> {
    let text = String::from_utf8_lossy(output);
    let mut records = text.split('\0');
    let mut steps = Vec::new();
    while let Some(record) = records.next() {
        // Between two commits, there can be something else.
        let Some(facts) = record.trim_start_matches('\n').strip_prefix(':') else {
            continue;
        };
        let Some(path) = records.next() else {
            break;
        };
        let facts: Vec<&str> = facts.split(' ').collect();
        let [before, after, from, to, _] = facts[..] else {
            continue;
        };
        let at = |mode: &str, commit: &str| (mode == "160000").then(|| commit.to_owned());
        let (from, to) = (at(before, from), at(after, to));
        if from.is_some() || to.is_some() {
            let path = path.to_owned();
            steps.push(Step { path, from, to });
        }
    }
    steps
}

/// What is different between two lists of `parse_noted`. Conflicts are left out.
pub fn steps_between(before: &[Noted], after: &[Noted]) -> Vec<Step> {
    let find = |all: &[Noted], path: &str| all.iter().find(|one| one.path == path).cloned();
    let mut paths: Vec<&str> = [before, after]
        .into_iter()
        .flatten()
        .map(|one| one.path.as_str())
        .collect();
    paths.sort_unstable();
    paths.dedup();
    let mut steps = Vec::new();
    for path in paths {
        let (old, new) = (find(before, path), find(after, path));
        let conflict = |one: &Option<Noted>| one.as_ref().is_some_and(|one| one.commit.is_none());
        if conflict(&old) || conflict(&new) {
            continue;
        }
        let (from, to) = (
            old.and_then(|one| one.commit),
            new.and_then(|one| one.commit),
        );
        if from != to {
            let path = path.to_owned();
            steps.push(Step { path, from, to });
        }
    }
    steps
}

/// A submodule with commits that the project needs and that nobody else can
/// get yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unpushed {
    pub path: String,
    pub commits: u32,
}

/// What goes away together with the folder of a submodule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loss {
    /// Its folder in the project. Its name, if there is no folder any more.
    pub path: String,
    /// Commits that no server has, as far as this computer knows.
    pub commits: u32,
    /// Files with changes, and new ones.
    pub files: usize,
    /// Backups that this program made of it, with something no server has.
    pub backups: usize,
    /// What Git ignores there: the first names.
    pub ignored: Vec<String>,
    pub more_ignored: bool,
    /// Identifies what was seen. The numbers can stay the same without it.
    pub state: String,
}

impl Loss {
    /// Only what Git ignores, such as packages that were installed. Nobody can
    /// push it.
    pub fn is_ignored_only(&self) -> bool {
        self.commits == 0 && self.files == 0 && self.backups == 0
    }
}

/// Whether this can be the name of a submodule, which becomes a folder inside
/// `.git`, or its folder in the project. Git refuses the others as well, but
/// older versions missed some.
pub fn is_plain(text: &str) -> bool {
    let climbs = text.split(['/', '\\']).any(|part| part == "..");
    let odd = text.starts_with(['-', '/', '\\']) || text.contains(char::is_control);
    !text.is_empty() && !climbs && !odd
}

/// Whether a submodule can be there. Nothing belongs into the folder in which
/// Git keeps its own files, whatever a system calls it.
pub fn is_place(path: &str) -> bool {
    is_plain(path) && !leads_there(path)
}

/// The folder that a user means for a new submodule, the way Git writes it.
/// `None` if it cannot be one inside the project.
pub fn folder_for(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if !is_plain(typed) {
        return None;
    }
    let parts = typed.split('/').filter(|part| !matches!(*part, "" | "."));
    let parts: Vec<&str> = parts.collect();
    let odd = |part: &&str| part.contains([':', '\\']) || leads_there(part);
    (!parts.is_empty() && !parts.iter().any(odd)).then(|| parts.join("/"))
}
