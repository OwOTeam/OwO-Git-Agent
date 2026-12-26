//! The settings files of the agents, as text. They belong to the user, and the
//! agents write them, too: nothing that somebody else has just written gets
//! lost here.

use std::io::Write;
use std::path::Path;

use crate::error::{EngineError, Result};
use crate::true_path::true_path;

/// Somebody else can write the file at the same moment.
const ATTEMPTS: usize = 3;

pub(crate) fn unreadable(path: &Path) -> EngineError {
    EngineError::new("skill_settings_unreadable", path.display().to_string())
}

/// `None` if there is no such file.
pub(crate) fn read(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(unreadable(path)),
    }
}

/// Changes a file that its agent can write at the same moment. Then `change`
/// gets the new text and tries again. `None` leaves the file as it is.
pub(crate) fn rewrite(path: &Path, change: impl Fn(&str) -> Result<Option<String>>) -> Result<()> {
    for _ in 0..ATTEMPTS {
        let before = read(path)?.unwrap_or_default();
        let Some(after) = change(&before)? else {
            return Ok(());
        };
        if replace_if(path, &before, &after)? {
            return Ok(());
        }
    }
    Err(EngineError::new("file_changed", path.display().to_string()))
}

/// Without a look at what is there now. Only to take back a change.
pub(crate) fn replace(path: &Path, text: &str) -> Result<()> {
    put(path, text, || Ok(true)).map(|_| ())
}

/// Returns `false` and changes nothing if somebody else has written the file
/// since it was `before`. An empty text stands for no file.
pub(crate) fn replace_if(path: &Path, before: &str, text: &str) -> Result<bool> {
    put(path, text, || Ok(read(path)?.unwrap_or_default() == before))
}

/// Writes next to the file and renames, so that a crash leaves either version.
/// A link stays a link, and the permissions stay as they were. `may` has the
/// last word: writing takes long enough for somebody else to come first.
fn put(path: &Path, text: &str, may: impl FnOnce() -> Result<bool>) -> Result<bool> {
    let target = true_path(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = target
        .parent()
        .ok_or_else(|| EngineError::code("bad_path"))?;
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    if let Ok(info) = std::fs::metadata(&target) {
        file.as_file().set_permissions(info.permissions())?;
    }
    if !may()? {
        return Ok(false);
    }
    file.persist(&target).map_err(|error| error.error)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn what_somebody_else_writes_meanwhile_is_not_lost() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        std::fs::write(&file, "a").unwrap();
        let calls = Cell::new(0);
        let add = |before: &str| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                // The agent saves something of its own.
                std::fs::write(&file, "b").unwrap();
            }
            Ok(Some(format!("{before}+")))
        };
        rewrite(&file, add).unwrap();
        assert_eq!(
            (std::fs::read_to_string(&file).unwrap(), calls.get()),
            ("b+".to_owned(), 2)
        );
        // It never stops. Then nothing of it is touched, and nothing is left behind.
        let error = rewrite(&file, |before| {
            std::fs::write(&file, format!("{before}c")).unwrap();
            Ok(Some("mine".to_owned()))
        });
        assert_eq!(error.unwrap_err().code, "file_changed");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "b+ccc");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn no_file_and_an_empty_one_are_the_same() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("new/settings.json");
        assert!(!replace_if(&file, "a", "b").unwrap());
        assert!(!file.exists());
        assert!(replace_if(&file, "", "b").unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "b");
    }
}
