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

pub use package_json::manager_of;

use owo_git_domain::packages::files::around;
use owo_git_domain::packages::{Group, Kind, List, Trouble};

use crate::error::EngineError;

/// What was found in the folder of one manifest.
pub struct Found {
    /// `Npm` for every `package.json`. The lock file says who really wrote it.
    pub kind: Kind,
    /// Relative to the project, and empty for the project itself.
    pub folder: String,
    pub manifest: Paper,
    /// The preferred one first. Only a `package.json` can have several.
    pub locks: Vec<Lock>,
}

pub struct Paper {
    pub path: String,
    /// The code of an error if it could not be read.
    pub bytes: Result<Vec<u8>, &'static str>,
}

pub enum Lock {
    /// With the package manager that wrote it.
    Paper(Kind, Paper),
    /// Written by a package manager that is not supported yet.
    Other { path: String, manager: &'static str },
}

impl Lock {
    fn path(self) -> String {
        match self {
            Lock::Paper(_, paper) => paper.path,
            Lock::Other { path, .. } => path,
        }
    }
}

/// What is known of a project so far. Every file is taken apart right after it
/// was read, so only one of them at a time is in the memory as a whole.
#[derive(Default)]
pub struct Reading {
    room: Room,
    package_json: Vec<package_json::Part>,
    cargo: Vec<cargo::Part>,
    go: Vec<go::Part>,
    dart: Vec<dart::Part>,
}

impl Reading {
    /// Takes a moment for large files, so it does not belong into an async
    /// function. The same is true for `groups`.
    pub fn add(&mut self, found: Found) {
        let room = &mut self.room;
        match found.kind {
            Kind::Npm | Kind::Pnpm | Kind::Yarn => {
                self.package_json.push(package_json::read(found, room));
            }
            Kind::Cargo => self.cargo.push(cargo::read(found, room)),
            Kind::Go => self.go.push(go::read(found, room)),
            Kind::Dart => self.dart.push(dart::read(found, room)),
        }
    }

    /// One group for every lock file, and the number of manifests that ask for
    /// nothing.
    pub fn groups(self) -> (Vec<Group>, usize) {
        let mut drafts = package_json::drafts(self.package_json);
        drafts.extend(cargo::drafts(self.cargo));
        drafts.extend(go::drafts(self.go));
        drafts.extend(dart::drafts(self.dart));
        drafts.sort_by(|a, b| a.folder.cmp(&b.folder));
        let all = drafts.len();
        let groups: Vec<Group> = drafts.into_iter().filter_map(Draft::finish).collect();
        let bare = all - groups.len();
        (groups, bare)
    }
}

/// How much of the lock files of a project may still be taken apart. A file
/// uses up as much of it as it has of the largest one of its kind: ten files
/// with a tenth of that are as much work as a single one.
struct Room(usize);

const WHOLE: usize = 1_000_000;

impl Default for Room {
    fn default() -> Self {
        Room(WHOLE)
    }
}

impl Room {
    /// The text of a lock file. See `text_of`.
    fn text_of<'a>(
        &mut self,
        paper: &'a Paper,
        marks: &[u8],
        most: usize,
    ) -> Result<&'a str, Trouble> {
        let text = text_of(paper, marks, most)?;
        let share = count(text.as_bytes(), marks) * WHOLE / most;
        match self.0.checked_sub(share) {
            Some(left) => self.0 = left,
            None => {
                let error = EngineError::code("packages_too_many");
                return Err(trouble(&paper.path, error));
            }
        }
        Ok(text)
    }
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
            let manifest = &self.files[0];
            let error = EngineError::code("packages_no_lock");
            self.troubles.push(trouble(manifest, error));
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
    let bytes = match &paper.bytes {
        Ok(bytes) => bytes,
        Err(code) => {
            let detail = paper.path.clone();
            return Err(trouble(&paper.path, EngineError { code, detail }));
        }
    };
    if count(bytes, marks) > most {
        return Err(too_large(&paper.path));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|error| unreadable(&paper.path, line_at(bytes, error.valid_up_to())))?;
    // Some editors on Windows put this mark in front.
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn count(bytes: &[u8], marks: &[u8]) -> usize {
    bytes.iter().filter(|byte| marks.contains(byte)).count()
}

fn trouble(path: &str, error: EngineError) -> Trouble {
    Trouble {
        path: path.to_owned(),
        code: error.code,
        detail: error.detail,
    }
}

fn too_large(path: &str) -> Trouble {
    trouble(path, EngineError::new("too_large", path))
}

fn unreadable(path: &str, line: usize) -> Trouble {
    let line = line.max(1).to_string();
    trouble(path, EngineError::new("packages_unreadable", line))
}

fn unsupported(path: &str, written_by: &str) -> Trouble {
    trouble(path, EngineError::new("packages_unsupported", written_by))
}

fn line_at(bytes: &[u8], place: usize) -> usize {
    let before = bytes.iter().take(place);
    before.filter(|byte| **byte == b'\n').count() + 1
}

/// The nearest folder further up that `is_wanted` says yes to.
fn above(folder: &str, is_wanted: impl Fn(&str) -> bool) -> Option<&str> {
    around(folder).find(|folder| is_wanted(folder))
}

#[cfg(test)]
mod tests;
