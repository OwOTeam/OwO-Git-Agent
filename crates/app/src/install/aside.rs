//! Where the old version goes. Windows does not delete a program that runs, but
//! lets it have another name, and it keeps that until it ends. Whoever installs
//! twice without ending it needs a second name, so none of them may be expected
//! to be free.

use std::path::{Path, PathBuf};

/// More than anybody leaves running.
const MOST: u32 = 100;

/// A name next to it that is free. Old ones that have ended are removed first.
pub fn free_name(place: &Path) -> PathBuf {
    clear(place);
    let first = place.with_extension("old");
    let others = (2..MOST).map(|number| place.with_extension(format!("old{number}")));
    std::iter::once(first.clone())
        .chain(others)
        // If the system does not want to say it, something is there.
        .find(|name| matches!(name.try_exists(), Ok(false)))
        .unwrap_or(first)
}

/// Removes all old ones that it can, and returns the others: they still run.
pub fn clear(place: &Path) -> Vec<PathBuf> {
    let (Some(folder), Some(stem)) = (place.parent(), place.file_stem()) else {
        return Vec::new();
    };
    let start = format!("{}.old", stem.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let is_old = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let number = name.strip_prefix(&start);
        number.is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(is_old)
        .filter(|path| remove(path).is_err())
        .collect()
}

fn remove(path: &Path) -> std::io::Result<()> {
    if path.symlink_metadata()?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Only Unix can pretend here that something cannot be removed.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Stands for a program that runs on Windows.
    #[allow(clippy::unwrap_used)]
    fn lock(folder: &Path, locked: bool) {
        let mode = if locked { 0o555 } else { 0o755 };
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn an_old_one_that_still_runs_is_in_nobodys_way() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        let program = at("owo-git-agent.exe");
        for name in ["owo-git-agent.old", "owo-git-agent.old2"] {
            std::fs::create_dir(at(name)).unwrap();
            std::fs::write(at(name).join("part"), "").unwrap();
            lock(&at(name), true);
        }
        if std::fs::write(at("owo-git-agent.old/more"), "").is_ok() {
            // An administrator can do everything, so nothing is locked.
            return;
        }
        // Not ours, or of another program.
        for name in ["owo-git-agent.older", "owo-git-agent-start.old"] {
            std::fs::write(at(name), "").unwrap();
        }
        std::fs::write(at("owo-git-agent.old3"), "ended").unwrap();

        assert_eq!(free_name(&program), at("owo-git-agent.old3"));
        assert!(!at("owo-git-agent.old3").exists());
        assert_eq!(clear(&program).len(), 2);

        lock(&at("owo-git-agent.old"), false);
        assert_eq!(clear(&program), [at("owo-git-agent.old2")]);
        assert_eq!(free_name(&program), at("owo-git-agent.old"));
        lock(&at("owo-git-agent.old2"), false);
        assert!(clear(&program).is_empty());
        assert!(at("owo-git-agent.older").exists() && at("owo-git-agent-start.old").exists());
    }
}
