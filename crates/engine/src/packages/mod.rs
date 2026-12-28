//! Reads the files of package managers. They come from the project, so nothing
//! in them can be trusted: they may be damaged, huge, or made to be slow.
//!
//! Nothing here opens a file or starts a program. The workspace brings the
//! bytes, and what comes out is only text to be shown.

mod allowance;
mod cargo;
mod dart;
mod depth;
mod go;
mod npm;
mod package_json;
mod pnpm;
mod yaml;
mod yarn;

use std::collections::HashSet;
use std::mem::take;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use owo_git_domain::packages::files::{Writer, around};
use owo_git_domain::packages::{Budget, Group, Kind, List, Package, Trouble};

pub use package_json::manager_of;

use allowance::Allowance;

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
    /// Lock files beside a `package.json` that do not count, because it asks
    /// for another package manager, or because npm prefers another one.
    pub unused: Vec<String>,
    /// The package manager that a `package.json` asks for, if there is no lock
    /// file of it.
    pub missing: Option<Writer>,
    /// The settings of Yarn beside its lock file.
    pub settings: Option<Paper>,
}

impl Found {
    pub fn new(kind: Kind, folder: &str, manifest: Paper) -> Self {
        Found {
            kind,
            folder: folder.to_owned(),
            manifest,
            locks: Vec::new(),
            unused: Vec::new(),
            missing: None,
            settings: None,
        }
    }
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
pub struct Reading {
    room: Room,
    for_files: Allowance,
    for_lists: Allowance,
    package_json: Vec<package_json::Part>,
    cargo: Vec<cargo::Part>,
    go: Vec<go::Part>,
    dart: Vec<dart::Part>,
}

impl Reading {
    /// Ends after a few seconds, or as soon as `stop` is set because nobody
    /// waits for it any more.
    pub fn new(stop: &Arc<AtomicBool>) -> Self {
        Reading::with(Allowance::for_files(stop), Allowance::for_lists(stop))
    }

    fn with(for_files: Allowance, for_lists: Allowance) -> Self {
        Reading {
            room: Room::default(),
            for_files,
            for_lists,
            package_json: Vec::new(),
            cargo: Vec::new(),
            go: Vec::new(),
            dart: Vec::new(),
        }
    }

    /// For finding and reading the files. It uses the same time.
    pub fn find<T>(&mut self, work: impl FnOnce(&Budget) -> T) -> T {
        self.for_files.spend(work)
    }

    /// Whether there is no time for another file.
    pub fn is_late(&self) -> bool {
        self.for_files.is_late()
    }

    /// Takes a moment for large files, so it does not belong into an async
    /// function. The same is true for `groups`.
    pub fn add(&mut self, found: Found) {
        let room = &mut self.room;
        let work = &mut self.for_files;
        match found.kind {
            Kind::Npm | Kind::Pnpm | Kind::Yarn => {
                let part = work.spend(|budget| package_json::read(found, room, budget));
                self.package_json.push(part);
            }
            Kind::Cargo => {
                let part = work.spend(|budget| cargo::read(found, room, budget));
                self.cargo.push(part);
            }
            Kind::Go => {
                let part = work.spend(|budget| go::read(found, room, budget));
                self.go.push(part);
            }
            Kind::Dart => {
                let part = work.spend(|budget| dart::read(found, room, budget));
                self.dart.push(part);
            }
        }
    }

    /// One group for every lock file, and the number of manifests that ask for
    /// nothing.
    pub fn groups(&mut self) -> (Vec<Group>, usize) {
        let work = &mut self.for_lists;
        let mut drafts = package_json::drafts(take(&mut self.package_json), work);
        drafts.extend(cargo::drafts(take(&mut self.cargo), work));
        drafts.extend(go::drafts(take(&mut self.go), work));
        drafts.extend(dart::drafts(take(&mut self.dart), work));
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

const LARGEST: usize = 1_000_000;

impl Default for Room {
    /// Three of the largest ones, or hundreds of usual ones.
    fn default() -> Self {
        Room(3 * LARGEST)
    }
}

impl Room {
    /// The text of a lock file. See `text_of`.
    fn text_of<'a>(
        &mut self,
        paper: &'a Paper,
        marks: &[u8],
        most: usize,
        budget: &Budget,
    ) -> Result<&'a str, Trouble> {
        let text = text_of(paper, marks, most, budget)?;
        let share = count(text.as_bytes(), marks) * LARGEST / most;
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
    /// Parts of the project itself.
    own: usize,
    packages: Vec<Package>,
    troubles: Vec<Trouble>,
}

impl Draft {
    fn new(kind: Kind, folder: String, files: Vec<String>) -> Self {
        Draft {
            kind,
            folder,
            files,
            has_lock: false,
            own: 0,
            packages: Vec::new(),
            troubles: Vec::new(),
        }
    }

    /// Puts the list together. If that is too much work, it names the file with
    /// the versions, which is the one after the manifest.
    fn fill(&mut self, work: &mut Allowance, list: impl FnOnce(&Budget) -> List) {
        let path = &self.files[usize::from(self.has_lock)];
        let (own, packages, checked) = work.spend(|budget| {
            let list = list(budget);
            (list.own, list.sorted(budget), not_over(path, budget))
        });
        self.own = own;
        self.packages = packages;
        self.troubles.extend(checked.err());
    }

    fn finish(mut self) -> Option<Group> {
        // Reading a file and making its list can find the same.
        let mut said = HashSet::new();
        self.troubles
            .retain(|one| said.insert((one.path.clone(), one.code, one.detail.clone())));
        if !self.has_lock && self.troubles.is_empty() {
            if self.packages.is_empty() {
                return None;
            }
            let manifest = &self.files[0];
            let error = EngineError::code("packages_no_lock");
            self.troubles.push(trouble(manifest, error));
        }
        let direct = self.packages.iter().filter(|one| one.direct).count();
        Some(Group {
            kind: self.kind,
            folder: self.folder,
            files: self.files,
            direct,
            brought: self.packages.len() - direct,
            own: self.own,
            packages: self.packages,
            left_out: 0,
            troubles: self.troubles,
        })
    }
}

/// Marks in a manifest. Even very large ones have only a few thousand.
const MOST_IN_MANIFEST: usize = 50_000;

/// The text of a file, as long as it does not have more of the marks between
/// values than a real one. Otherwise a few megabytes could fill the memory.
fn text_of<'a>(
    paper: &'a Paper,
    marks: &[u8],
    most: usize,
    budget: &Budget,
) -> Result<&'a str, Trouble> {
    let bytes = match &paper.bytes {
        Ok(bytes) => bytes,
        Err(code) => {
            let detail = paper.path.clone();
            return Err(trouble(&paper.path, EngineError::new(code, detail)));
        }
    };
    budget.spend(bytes.len());
    not_over(&paper.path, budget)?;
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

/// For everything that counts its steps: what came out is only used if there
/// were enough of them. Otherwise something is missing in it.
fn not_over(path: &str, budget: &Budget) -> Result<(), Trouble> {
    if budget.is_over() {
        return Err(tangled(path));
    }
    Ok(())
}

fn tangled(path: &str) -> Trouble {
    trouble(path, EngineError::code("packages_tangled"))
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
