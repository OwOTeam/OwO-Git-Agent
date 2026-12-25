//! Reads the files of package managers. They come from the project, so nothing
//! in them can be trusted: they may be damaged, huge, or made to be slow.
//!
//! Nothing here opens a file or starts a program. The workspace brings the
//! bytes, and what comes out is only text to be shown.

mod cargo;
mod dart;
mod depth;
mod go;
mod npm;
mod package_json;
mod pnpm;
mod yaml;
mod yarn;

use owo_git_domain::packages::files::folder_of;
use owo_git_domain::packages::{Group, Kind, List, Trouble};

use crate::error::EngineError;

/// What was found in the folder of one manifest.
pub struct Found {
    /// For a `package.json` it is the one that wrote the lock file.
    pub kind: Kind,
    /// Relative to the project, and empty for the project itself.
    pub folder: String,
    pub manifest: Paper,
    pub lock: Option<Lock>,
}

pub struct Paper {
    pub path: String,
    /// The code of an error if it could not be read.
    pub bytes: Result<Vec<u8>, &'static str>,
}

pub enum Lock {
    Paper(Paper),
    /// Written by a package manager that is not supported yet.
    Other {
        path: String,
        manager: &'static str,
    },
}

/// One group for every lock file, and the number of manifests that ask for
/// nothing. Takes a moment for large files, so it does not belong into an async
/// function.
pub fn groups(found: Vec<Found>) -> (Vec<Group>, usize) {
    let mut found = found;
    let mut take = |kinds: &[Kind]| -> Vec<Found> {
        found
            .extract_if(.., |one| kinds.contains(&one.kind))
            .collect()
    };
    let mut drafts = package_json::drafts(take(&[Kind::Npm, Kind::Pnpm, Kind::Yarn]));
    drafts.extend(cargo::drafts(take(&[Kind::Cargo])));
    drafts.extend(go::drafts(take(&[Kind::Go])));
    drafts.extend(dart::drafts(take(&[Kind::Dart])));
    drafts.sort_by(|a, b| a.folder.cmp(&b.folder));
    let all = drafts.len();
    let groups: Vec<Group> = drafts.into_iter().filter_map(Draft::finish).collect();
    let bare = all - groups.len();
    (groups, bare)
}

/// A group while it is put together.
struct Draft {
    kind: Kind,
    folder: String,
    files: Vec<String>,
    /// The exact versions are known. Otherwise, a manifest that asks for
    /// nothing is not worth a group.
    has_lock: bool,
    list: List,
    troubles: Vec<Trouble>,
}

impl Draft {
    fn finish(mut self) -> Option<Group> {
        let own = self.list.own;
        let packages = self.list.sorted();
        if !self.has_lock && self.troubles.is_empty() {
            if packages.is_empty() {
                return None;
            }
            self.troubles.push(Trouble {
                path: self.files[0].clone(),
                code: EngineError::code("packages_no_lock").code,
                detail: String::new(),
            });
        }
        let direct = packages.iter().filter(|one| one.direct).count();
        Some(Group {
            kind: self.kind,
            folder: self.folder,
            files: self.files,
            direct,
            brought: packages.len() - direct,
            own,
            packages,
            left_out: 0,
            troubles: self.troubles,
        })
    }
}

/// The text of a file, as long as it does not have more of the marks between
/// values than a real one. Otherwise a few megabytes could fill the memory.
fn text_of<'a>(paper: &'a Paper, marks: &[u8], most: usize) -> Result<&'a str, Trouble> {
    let trouble = |code, detail: String| Trouble {
        path: paper.path.clone(),
        code,
        detail,
    };
    let bytes = match &paper.bytes {
        Ok(bytes) => bytes,
        Err(code) => return Err(trouble(code, paper.path.clone())),
    };
    if bytes.iter().filter(|byte| marks.contains(byte)).count() > most {
        return Err(trouble("too_large", paper.path.clone()));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|error| unreadable(&paper.path, line_at(bytes, error.valid_up_to())))?;
    // Some editors on Windows put this mark in front.
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn unreadable(path: &str, line: usize) -> Trouble {
    let EngineError { code, detail } =
        EngineError::new("packages_unreadable", line.max(1).to_string());
    Trouble {
        path: path.to_owned(),
        code,
        detail,
    }
}

fn unsupported(path: &str, written_by: &str) -> Trouble {
    let EngineError { code, detail } = EngineError::new("packages_unsupported", written_by);
    Trouble {
        path: path.to_owned(),
        code,
        detail,
    }
}

fn incomplete(path: &str) -> Trouble {
    Trouble {
        path: path.to_owned(),
        code: EngineError::code("packages_incomplete").code,
        detail: String::new(),
    }
}

fn line_at(bytes: &[u8], place: usize) -> usize {
    let before = bytes.iter().take(place);
    before.filter(|byte| **byte == b'\n').count() + 1
}

/// The nearest folder further up that `is_wanted` says yes to.
fn above(folder: &str, is_wanted: impl Fn(&str) -> bool) -> Option<&str> {
    let mut folder = folder;
    while !folder.is_empty() {
        folder = folder_of(folder);
        if is_wanted(folder) {
            return Some(folder);
        }
    }
    None
}

#[cfg(test)]
mod tests;
