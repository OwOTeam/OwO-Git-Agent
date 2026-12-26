//! Deletes the files of one conversation: all of them, or none. Each gets
//! another name first. What cannot be renamed cannot be deleted either, for
//! example because a program on Windows has it open, and a name can be given
//! back.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// Behind the name of a file that is about to be deleted.
const ENDING: &str = ".deleted";

/// Held while files have such names, so that nobody takes them for left behind.
static BUSY: Mutex<()> = Mutex::new(());

/// How files are renamed and deleted. A test lets that fail.
pub(super) struct System<'a> {
    pub rename: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
    pub remove: &'a dyn Fn(&Path) -> io::Result<()>,
}

impl Default for System<'_> {
    fn default() -> Self {
        System {
            rename: &|from, to| std::fs::rename(from, to),
            remove: &|file| std::fs::remove_file(file),
        }
    }
}

#[derive(Debug)]
pub(super) enum Failure {
    /// Nothing was deleted.
    Kept(io::Error),
    /// Some of the files are gone, and the others could not be deleted.
    Partly(io::Error),
}

pub(super) fn delete_all(files: &[&Path], system: &System) -> Result<(), Failure> {
    let _busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
    let remove = |name: &Path, file: &Path| match (system.remove)(name) {
        // Somebody else was faster.
        Err(error) if error.kind() == ErrorKind::NotFound && !file.exists() => Ok(()),
        done => done,
    };
    if let [file] = files {
        return remove(file, file).map_err(Failure::Kept);
    }
    for (at, file) in files.iter().enumerate() {
        if let Err(error) = (system.rename)(file, &aside(file)) {
            give_back(&files[..at], system);
            return Err(Failure::Kept(error));
        }
    }
    let mut left = None;
    for (at, file) in files.iter().enumerate() {
        let Err(error) = remove(&aside(file), file) else {
            continue;
        };
        if at == 0 {
            give_back(files, system);
            return Err(Failure::Kept(error));
        }
        // It is too late for all of them.
        give_back(&[file], system);
        left = left.or(Some(error));
    }
    left.map_or(Ok(()), |error| Err(Failure::Partly(error)))
}

/// One that does not get its name back now gets it from [`restored`], and is no
/// reason to leave out the others.
fn give_back(files: &[&Path], system: &System) {
    for file in files.iter().filter(|file| !file.exists()) {
        if let Err(error) = (system.rename)(&aside(file), file) {
            tracing::warn!(%error, "a conversation did not get its name back");
        }
    }
}

fn aside(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(ENDING);
    PathBuf::from(name)
}

/// For every file that is found in a folder of conversations. If the program was
/// stopped while it deleted one, what is left of it gets its name back, and
/// nobody has to know that it was gone.
pub(in crate::talks) fn restored(found: PathBuf) -> PathBuf {
    let Some(file) = without_ending(&found) else {
        return found;
    };
    let _busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
    if file.exists() {
        return found;
    }
    match std::fs::rename(&found, &file) {
        Ok(()) => {
            tracing::info!("a conversation that was not deleted to the end is back");
            file
        }
        Err(error) => {
            tracing::debug!(%error, "a conversation did not get its name back");
            found
        }
    }
}

fn without_ending(file: &Path) -> Option<PathBuf> {
    let name = file.to_str()?.strip_suffix(ENDING)?;
    let is_ours = name.ends_with(".jsonl") || name.ends_with(".jsonl.zst");
    is_ours.then(|| PathBuf::from(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(tempfile::TempDir);

    impl Folder {
        fn with(names: &[&str]) -> (Self, Vec<PathBuf>) {
            let folder = tempfile::tempdir().unwrap();
            let files = names.iter().map(|name| folder.path().join(name));
            let files: Vec<PathBuf> = files.collect();
            for file in &files {
                std::fs::write(file, file.to_str().unwrap()).unwrap();
            }
            (Folder(folder), files)
        }

        fn names(&self) -> Vec<String> {
            let items = std::fs::read_dir(self.0.path()).unwrap().flatten();
            let names = items.map(|item| item.file_name().to_string_lossy().into_owned());
            let mut names: Vec<String> = names.collect();
            names.sort();
            names
        }
    }

    const THREE: [&str; 3] = ["a.jsonl", "b.jsonl", "c.jsonl"];

    fn paths(files: &[PathBuf]) -> Vec<&Path> {
        files.iter().map(PathBuf::as_path).collect()
    }

    fn denied<T>() -> io::Result<T> {
        Err(ErrorKind::PermissionDenied.into())
    }

    fn is(file: &Path, name: &str) -> bool {
        file.file_name().is_some_and(|own| own == name)
    }

    #[test]
    fn all_of_them_go() {
        let (folder, files) = Folder::with(&["a.jsonl", "b.jsonl.zst", "other.jsonl"]);
        delete_all(&paths(&files[..2]), &System::default()).unwrap();
        assert_eq!(folder.names(), ["other.jsonl"]);
        // Gone already is as good.
        delete_all(&paths(&files[..1]), &System::default()).unwrap();
    }

    #[test]
    fn one_name_that_cannot_be_given_back_does_not_stop_the_others() {
        let (folder, files) = Folder::with(&THREE);
        let system = System {
            rename: &|from, to| match is(from, "c.jsonl") || is(to, "a.jsonl") {
                true => denied(),
                false => std::fs::rename(from, to),
            },
            ..System::default()
        };
        let failed = delete_all(&paths(&files), &system);
        assert!(matches!(failed, Err(Failure::Kept(_))));
        assert_eq!(folder.names(), ["a.jsonl.deleted", "b.jsonl", "c.jsonl"]);
    }

    #[test]
    fn if_the_first_one_stays_all_of_them_do() {
        let (folder, files) = Folder::with(&THREE);
        let system = System {
            remove: &|_| denied(),
            ..System::default()
        };
        let failed = delete_all(&paths(&files), &system);
        assert!(matches!(failed, Err(Failure::Kept(_))));
        assert_eq!(folder.names(), THREE);
    }

    #[test]
    fn what_cannot_be_deleted_has_its_name_again() {
        let (folder, files) = Folder::with(&THREE);
        let system = System {
            remove: &|file| match is(file, "b.jsonl.deleted") {
                true => denied(),
                false => std::fs::remove_file(file),
            },
            ..System::default()
        };
        let failed = delete_all(&paths(&files), &system);
        assert!(matches!(failed, Err(Failure::Partly(_))));
        assert_eq!(folder.names(), ["b.jsonl"]);
    }

    #[test]
    fn what_is_left_of_an_interrupted_deletion_comes_back() {
        let names = ["a.jsonl.deleted", "b.jsonl.zst.deleted", "notes.deleted"];
        let (folder, files) = Folder::with(&names);
        let back: Vec<PathBuf> = files.iter().cloned().map(restored).collect();
        assert_eq!(folder.names(), ["a.jsonl", "b.jsonl.zst", "notes.deleted"]);
        assert!(is(&back[0], "a.jsonl") && back[2] == files[2]);
        // Something else has the name now.
        std::fs::write(&files[0], "old").unwrap();
        assert_eq!(restored(files[0].clone()), files[0]);
        assert_ne!(std::fs::read_to_string(&back[0]).unwrap(), "old");
    }
}
