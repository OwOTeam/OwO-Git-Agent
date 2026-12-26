//! Many small files of the working folder, one after the other. This is for a
//! thread of its own: it waits for the disk, which an async function must not.

use std::collections::HashMap;
use std::fs::{File, symlink_metadata};
use std::io::{ErrorKind, Read};
use std::path::Path;

use owo_git_domain::packages::files::{around, folder_of};

use super::Git;
use crate::error::{EngineError, Result};

/// What was found where a folder should be.
#[derive(Clone, Copy, PartialEq)]
enum Found {
    Folder,
    Nothing,
    /// A link, for example, which could lead out of the project.
    Other,
}

pub struct SmallFiles<'a> {
    git: &'a Git,
    /// Many files are in the same folders, so every folder is asked for once.
    folders: HashMap<String, Found>,
}

impl<'a> SmallFiles<'a> {
    pub fn new(git: &'a Git) -> Self {
        SmallFiles {
            git,
            folders: HashMap::new(),
        }
    }

    /// Git may also ignore the file. `None` if there is none. A link is
    /// refused.
    pub fn read(&mut self, path: &str, most: u64) -> Result<Option<Vec<u8>>> {
        let file = self.git.inside(path)?;
        let refused = || EngineError::new("bad_path", path);
        match self.folder(folder_of(path)) {
            Found::Folder => {}
            Found::Nothing => return Ok(None),
            Found::Other => return Err(refused()),
        }
        match look(&file, |info| info.is_file())? {
            Found::Folder => {}
            Found::Nothing => return Ok(None),
            Found::Other => return Err(refused()),
        }
        let mut bytes = Vec::new();
        // It could grow meanwhile, so the size is counted and not asked for.
        let mut reader = File::open(&file)?.take(most + 1);
        reader.read_to_end(&mut bytes)?;
        if bytes.len() as u64 > most {
            return Err(EngineError::new("too_large", path));
        }
        Ok(Some(bytes))
    }

    pub fn has(&mut self, path: &str) -> bool {
        let Ok(file) = self.git.inside(path) else {
            return false;
        };
        let is_in_folder = self.folder(folder_of(path)) == Found::Folder;
        is_in_folder && symlink_metadata(file).is_ok_and(|info| info.is_file())
    }

    /// Whether the folder and all around it are real ones. Those that are very
    /// deep are left out, as their names alone could fill the memory.
    fn folder(&mut self, folder: &str) -> Found {
        if folder.is_empty() {
            return Found::Folder;
        }
        if let Some(found) = self.folders.get(folder) {
            return *found;
        }
        let known = |folder: &&str| folder.is_empty() || self.folders.contains_key(*folder);
        let mut unknown = vec![folder];
        let mut last = "";
        for outer in around(folder) {
            last = outer;
            if known(&outer) {
                break;
            }
            unknown.push(outer);
        }
        let mut found = match self.folders.get(last) {
            Some(found) => *found,
            None if last.is_empty() => Found::Folder,
            None => return Found::Other,
        };
        while let Some(next) = unknown.pop() {
            if found == Found::Folder {
                let place = self.git.path().join(next);
                found = look(&place, |info| info.is_dir()).unwrap_or(Found::Other);
            }
            self.folders.insert(next.to_owned(), found);
        }
        found
    }
}

/// `Folder` also stands for a file, if that is what `is_right` looks for.
fn look(place: &Path, is_right: fn(&std::fs::Metadata) -> bool) -> Result<Found> {
    match symlink_metadata(place) {
        Ok(info) if is_right(&info) => Ok(Found::Folder),
        Ok(_) => Ok(Found::Other),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Found::Nothing),
        Err(error) => Err(error.into()),
    }
}
