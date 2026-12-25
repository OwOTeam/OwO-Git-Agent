//! Finds a program as the command line of Windows does. There, `npm` is a file
//! called `npm.cmd`, and only `.exe` is found without its ending.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The program for a word. Whatever is not found stays as it is, so that the
/// system says what is wrong.
pub fn program(word: &OsStr) -> OsString {
    if !cfg!(windows) {
        return word.to_owned();
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let endings = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_owned());
    let folders = std::env::split_paths(&paths);
    find(Path::new(word), folders, &endings).map_or_else(|| word.to_owned(), PathBuf::into)
}

fn find(word: &Path, folders: impl Iterator<Item = PathBuf>, endings: &str) -> Option<PathBuf> {
    if word.extension().is_some() {
        return None;
    }
    let with = |place: PathBuf| {
        let names = endings.split(';').filter(|ending| !ending.is_empty());
        let mut files = names.map(move |ending| {
            let mut name = place.clone().into_os_string();
            name.push(ending.to_lowercase());
            PathBuf::from(name)
        });
        files.find(|file| file.is_file())
    };
    // With a folder in it, it is that file and no other.
    if word.components().count() > 1 {
        return with(word.to_owned());
    }
    folders.map(|folder| folder.join(word)).find_map(with)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_scripts_by_their_short_name() {
        let folder = tempfile::tempdir().unwrap();
        let (one, two) = (folder.path().join("one"), folder.path().join("two"));
        for (at, name) in [(&one, "npm"), (&two, "npm.cmd"), (&two, "cargo.exe")] {
            std::fs::create_dir_all(at).unwrap();
            std::fs::write(at.join(name), "").unwrap();
        }
        let folders = || [one.clone(), two.clone()].into_iter();
        let found = |word: &Path| find(word, folders(), ".COM;.EXE;.CMD");
        assert_eq!(found(Path::new("npm")), Some(two.join("npm.cmd")));
        assert_eq!(found(Path::new("cargo")), Some(two.join("cargo.exe")));
        assert_eq!(found(Path::new("cargo.exe")), None);
        assert_eq!(found(Path::new("go")), None);
        assert_eq!(found(&two.join("npm")), Some(two.join("npm.cmd")));
        assert_eq!(found(&one.join("npm")), None);
    }
}
