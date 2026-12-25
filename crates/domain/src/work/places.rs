//! Where a file belongs. Two agents that change the same file in the same
//! folder disturb each other. In two work trees they only meet when merging.

use std::path::{Path, PathBuf};

/// The innermost of `roots` that holds the file, and the way to it from there.
/// `None` for a file outside of all.
pub fn placed(file: &str, roots: &[PathBuf]) -> Option<(String, String)> {
    let file = Path::new(file);
    let holding = roots.iter().filter(|root| file.starts_with(root));
    let root = holding.max_by_key(|root| root.components().count())?;
    let inside = file.strip_prefix(root).ok()?;
    let parts: Vec<_> = inside
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    let is_plain = !parts.is_empty() && !parts.iter().any(|part| part == "..");
    is_plain.then(|| (root.to_string_lossy().into_owned(), parts.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_innermost_folder_counts() {
        let roots = [PathBuf::from("/p"), PathBuf::from("/p/.trees/x")];
        let of = |file| placed(file, &roots);
        let place = |root: &str, path: &str| Some((root.to_owned(), path.to_owned()));
        assert_eq!(of("/p/src/a.rs"), place("/p", "src/a.rs"));
        assert_eq!(of("/p/.trees/x/src/a.rs"), place("/p/.trees/x", "src/a.rs"));
        for outside in ["/tmp/a.rs", "/pp/a.rs", "/p", "/p/../q/a.rs", "a.rs"] {
            assert_eq!(of(outside), None, "{outside}");
        }
    }
}
