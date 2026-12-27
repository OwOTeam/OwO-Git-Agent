//! Looks for repositories below a folder.

use std::path::{Path, PathBuf};

use owo_git_domain::ignore::is_generated;

const MAX_FOUND: usize = 500;
/// Without asking Git. An empty `.git` is none: the sandbox of Codex leaves one
/// in every folder in which it may write.
pub fn is_repository(folder: &Path) -> bool {
    let git = folder.join(".git");
    git.is_file() || git.join("HEAD").exists()
}

/// Searches a few levels deep. A repository is not searched any further, so
/// submodules and vendored sources do not show up as projects.
pub fn scan_for_repositories(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut waiting = vec![(root.to_path_buf(), depth)];
    while let Some((folder, depth)) = waiting.pop() {
        if found.len() >= MAX_FOUND {
            break;
        }
        if is_repository(&folder) {
            found.push(folder);
            continue;
        }
        if depth == 0 {
            continue;
        }
        // A folder without permission is skipped like an empty one.
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            // `file_type` does not follow links, which rules out loops.
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder && !name.starts_with('.') && !is_generated(&name) {
                waiting.push((entry.path(), depth - 1));
            }
        }
    }
    found.sort();
    found
}
