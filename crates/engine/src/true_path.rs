//! Where a folder or a file really is.

use std::io;
use std::path::{Path, PathBuf};

/// Without links and other detours, so that two names of the same place can be
/// compared. Windows marks such a path with `\\?\`. Git does not understand
/// that, and never reports it, so this is the only place that may ask the
/// system (`scripts/check_layers.py`).
pub fn true_path(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    path.as_ref().canonicalize().map(without_mark)
}

/// The same for a folder that can be gone: what is above it can still lead
/// through a link, or have a short name on Windows. So a folder is called the
/// same before and after somebody deletes it.
pub fn real(path: &Path) -> PathBuf {
    for place in path.ancestors() {
        if let (Ok(whole), Ok(rest)) = (true_path(place), path.strip_prefix(place)) {
            return whole.components().chain(rest.components()).collect();
        }
    }
    path.to_path_buf()
}

fn without_mark(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(plain) if !plain.starts_with("UNC") => plain.into(),
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_no_mark_that_git_does_not_know() {
        let of = |text: &str| without_mark(text.into()).display().to_string();
        assert_eq!(of(r"\\?\C:\a b\c"), r"C:\a b\c");
        // On another computer, this form is the only one that says so.
        assert_eq!(of(r"\\?\UNC\server\a"), r"\\?\UNC\server\a");
        assert_eq!(of("/a/b"), "/a/b");
        let folder = tempfile::tempdir().unwrap();
        let real = true_path(folder.path()).unwrap();
        assert!(!real.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(true_path(&real).unwrap(), real);
        assert!(true_path(folder.path().join("gone")).is_err());
    }
}
