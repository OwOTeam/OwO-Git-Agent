//! Adds up what a folder takes up on the disk. Only reads names and sizes.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs::{DirEntry, Metadata};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use owo_git_domain::storage::{Folder, Kind, Kinds};
use serde::Serialize;

/// The largest files of the whole project.
const MOST_FILES: usize = 50;
/// Nobody makes folders this deep, but a broken program might.
const DEEPEST: usize = 200;

/// The disk that the project is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Disk {
    pub size: u64,
    /// What this user can still fill.
    pub free: u64,
}

impl Disk {
    /// `None` if the system does not tell.
    pub fn of(folder: &Path) -> Option<Self> {
        let facts = fs4::statvfs(folder).ok()?;
        Some(Disk {
            size: facts.total_space(),
            free: facts.available_space(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BigFile {
    pub path: String,
    pub size: u64,
    pub kind: Kind,
}

/// Ends the count when nobody waits for it any more. For Go readers: what
/// `defer cancel()` does for a context.
#[derive(Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn flag(&self) -> Arc<AtomicBool> {
        self.0.clone()
    }
}

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Goes through all folders. Takes seconds for a large project.
pub struct Counter<'a> {
    kinds: &'a Kinds,
    stop: &'a AtomicBool,
    /// Files that have a second name elsewhere take up their space once.
    #[cfg(unix)]
    seen: std::collections::HashSet<(u64, u64)>,
    #[cfg(unix)]
    device: Option<u64>,
    /// The smallest of the largest comes out first.
    largest: BinaryHeap<Reverse<(u64, Reverse<String>, Kind)>>,
    /// Folders that could not be read.
    pub skipped: u64,
}

impl<'a> Counter<'a> {
    pub fn new(kinds: &'a Kinds, stop: &'a AtomicBool) -> Self {
        Counter {
            kinds,
            stop,
            #[cfg(unix)]
            seen: std::collections::HashSet::new(),
            #[cfg(unix)]
            device: None,
            largest: BinaryHeap::new(),
            skipped: 0,
        }
    }

    pub fn count(&mut self, root: &Path) -> std::io::Result<Folder> {
        let info = root.symlink_metadata()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            self.device = Some(info.dev());
        }
        Ok(self.folder(root, "", "", Kind::Tracked, &info, 0))
    }

    /// The largest first.
    pub fn largest(self) -> Vec<BigFile> {
        let files = self.largest.into_sorted_vec();
        files
            .into_iter()
            .map(|Reverse((size, Reverse(path), kind))| BigFile { path, size, kind })
            .collect()
    }

    fn folder(
        &mut self,
        place: &Path,
        path: &str,
        name: &str,
        kind: Kind,
        info: &Metadata,
        depth: usize,
    ) -> Folder {
        let mut folder = Folder::new(name, kind, self.size(info));
        let entries = std::fs::read_dir(place).and_then(Iterator::collect::<Result<Vec<_>, _>>);
        let Ok(mut entries) = entries else {
            self.skipped += 1;
            return folder;
        };
        // Always in the same order, so that a file with two names is always
        // counted in the same place.
        entries.sort_by_key(DirEntry::file_name);
        for entry in entries {
            if self.stop.load(Ordering::Relaxed) {
                break;
            }
            // Of a link itself, not of what it points to. A file that has just
            // been deleted is no mistake.
            let Ok(info) = entry.metadata() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = match path {
                "" => name.clone(),
                _ => format!("{path}/{name}"),
            };
            let kind = self.kinds.of(&path, kind);
            if !info.is_dir() {
                let size = self.size(&info);
                self.note_large(&path, kind, size);
                folder.add_file(&name, kind, size);
            } else if depth == DEEPEST {
                self.skipped += 1;
            } else if self.is_here(&info) {
                folder.add_folder(self.folder(&entry.path(), &path, &name, kind, &info, depth + 1));
            }
        }
        folder.finish();
        folder
    }

    fn note_large(&mut self, path: &str, kind: Kind, size: u64) {
        let full = self.largest.len() == MOST_FILES;
        let smallest = self.largest.peek().map_or(0, |Reverse((size, ..))| *size);
        if size == 0 || full && size <= smallest {
            return;
        }
        if full {
            self.largest.pop();
        }
        let item = (size, Reverse(path.to_owned()), kind);
        self.largest.push(Reverse(item));
    }

    /// Other disks can be mounted inside of a project.
    #[cfg(unix)]
    fn is_here(&self, info: &Metadata) -> bool {
        use std::os::unix::fs::MetadataExt;
        self.device == Some(info.dev())
    }

    #[cfg(not(unix))]
    fn is_here(&self, _info: &Metadata) -> bool {
        true
    }

    /// What it takes up, which can be less than what is in it.
    #[cfg(unix)]
    fn size(&mut self, info: &Metadata) -> u64 {
        use std::os::unix::fs::MetadataExt;
        if info.nlink() > 1 && !info.is_dir() && !self.seen.insert((info.dev(), info.ino())) {
            return 0;
        }
        // Always in units of 512, whatever the disk uses.
        info.blocks() * 512
    }

    /// Windows does not tell without opening every file.
    #[cfg(not(unix))]
    fn size(&mut self, info: &Metadata) -> u64 {
        if info.is_dir() { 0 } else { info.len() }
    }
}
