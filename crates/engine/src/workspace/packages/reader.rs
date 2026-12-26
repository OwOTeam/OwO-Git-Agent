//! Reads a manifest and the lock files beside it, as long as all of them
//! together do not get too large.

use owo_git_domain::packages::Kind;
use owo_git_domain::packages::files::{
    CARGO_LOCK, GO_SUM, PACKAGE_JSON_LOCKS, PUBSPEC_LOCK, Writer, YARN_SETTINGS, folder_of, join,
};

use crate::git::{Git, SmallFiles};
use crate::packages::{Found, Lock, Paper, manager_of};

const LARGEST_MANIFEST: u64 = 1_000_000;
/// Of all manifests together. A usual one has 2 KB, and every wish in it is
/// compared with the lock file.
const MOST_MANIFEST_BYTES: u64 = 4_000_000;
/// A project with 10,000 packages has about 5 MB.
const LARGEST_NPM_LOCK: u64 = 32_000_000;
/// The same project would have about 4 MB in the formats of pnpm and Yarn.
const LARGEST_OTHER_LOCK: u64 = 16_000_000;
/// And about 3 MB in this one, which takes more memory.
const LARGEST_CARGO_LOCK: u64 = 4_000_000;
/// Large real ones have about 400 KB.
const LARGEST_GO_SUM: u64 = 8_000_000;
/// 500 packages have about 120 KB.
const LARGEST_PUBSPEC_LOCK: u64 = 4_000_000;
/// Of all files together.
const MOST_BYTES: u64 = 100_000_000;

pub(super) struct Reader<'a> {
    files: SmallFiles<'a>,
    /// Bytes that may still be read.
    left: u64,
    left_for_manifests: u64,
}

impl<'a> Reader<'a> {
    pub fn new(git: &'a Git) -> Self {
        Reader {
            files: SmallFiles::new(git),
            left: MOST_BYTES,
            left_for_manifests: MOST_MANIFEST_BYTES,
        }
    }

    /// A manifest with what is beside it. `None` if it is not there any more.
    pub fn found(&mut self, kind: Kind, path: &str) -> Option<Found> {
        let manifest = self.manifest(path)?;
        let mut found = Found::new(kind, folder_of(path), manifest);
        match kind {
            Kind::Npm | Kind::Pnpm | Kind::Yarn => self.beside_package_json(&mut found),
            Kind::Cargo | Kind::Go | Kind::Dart => self.only_lock(&mut found),
        }
        Some(found)
    }

    /// `None` if there is no such file. Why it could not be read is part of
    /// the answer, so that one bad file does not hide the others.
    fn read(&mut self, path: String, most: u64) -> Option<Paper> {
        let bytes = match self.files.read(&path, most.min(self.left)) {
            Ok(bytes) => Ok(bytes?),
            Err(error) => Err(error.code),
        };
        self.left -= bytes.as_ref().map_or(0, |bytes| bytes.len() as u64);
        Some(Paper { path, bytes })
    }

    pub fn manifest(&mut self, path: &str) -> Option<Paper> {
        let most = LARGEST_MANIFEST.min(self.left_for_manifests);
        let paper = self.read(path.to_owned(), most)?;
        let size = paper.bytes.as_ref().map_or(0, Vec::len);
        self.left_for_manifests -= size as u64;
        Some(paper)
    }

    /// Of the package managers with one kind of lock file.
    fn only_lock(&mut self, found: &mut Found) {
        let (name, most) = match found.kind {
            Kind::Cargo => (CARGO_LOCK, LARGEST_CARGO_LOCK),
            Kind::Go => (GO_SUM, LARGEST_GO_SUM),
            _ => (PUBSPEC_LOCK, LARGEST_PUBSPEC_LOCK),
        };
        let paper = self.read(join(&found.folder, name), most);
        let lock = paper.map(|paper| Lock::Paper(found.kind, paper));
        found.locks.extend(lock);
    }

    /// The lock file of the package manager that the manifest asks for. If it
    /// asks for none, or has no such file, one of each that is there: often an
    /// old one was left behind, and nobody can tell which.
    fn beside_package_json(&mut self, found: &mut Found) {
        let wanted = manager_of(&found.manifest);
        let mut names = PACKAGE_JSON_LOCKS;
        // The order stays the same otherwise.
        names.sort_by_key(|(_, writer)| Some(*writer) != wanted);
        let mut read: Vec<Writer> = Vec::new();
        for (name, writer) in names {
            let path = join(&found.folder, name);
            // npm has two of them, and only the first one counts.
            let is_decided = wanted.is_some_and(|wanted| read.contains(&wanted));
            if is_decided || read.contains(&writer) {
                if self.files.has(&path) {
                    found.unused.push(path);
                }
            } else if let Some(lock) = self.lock(path, writer) {
                read.push(writer);
                found.locks.push(lock);
            }
        }
        found.missing = wanted.filter(|wanted| !read.contains(wanted));
        if read.contains(&Writer::Known(Kind::Yarn)) {
            found.settings = self.manifest(&join(&found.folder, YARN_SETTINGS));
        }
    }

    fn lock(&mut self, path: String, writer: Writer) -> Option<Lock> {
        match writer {
            Writer::Known(kind) => {
                let most = match kind {
                    Kind::Npm => LARGEST_NPM_LOCK,
                    _ => LARGEST_OTHER_LOCK,
                };
                let paper = self.read(path, most)?;
                Some(Lock::Paper(kind, paper))
            }
            Writer::Other(manager) => {
                let is_there = self.files.has(&path);
                is_there.then_some(Lock::Other { path, manager })
            }
        }
    }
}
