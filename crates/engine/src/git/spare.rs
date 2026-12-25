//! Files that only the user has. Git ignores them, so they are in no commit and
//! no backup.

use std::path::Path;

use owo_git_domain::ignore::is_generated;

use super::Git;
use crate::error::Result;

impl Git {
    /// What Git ignores here and nobody can make again, as far as names tell. A
    /// folder that has nothing else in it is one entry, with a slash.
    pub async fn only_here(&self) -> Result<Vec<String>> {
        let home = self.path();
        let mut paths = self.ignored_files().await?;
        paths.retain(|path| match path.strip_suffix('/') {
            Some(folder) => holds_files(&home.join(folder)),
            None => !home.join(path).is_symlink(),
        });
        Ok(paths)
    }
}

/// Whether something would be missed without this folder. Links are not, such as
/// those to the skill pack, and neither is what can be made again.
fn holds_files(folder: &Path) -> bool {
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        if is_generated(&name) {
            continue;
        }
        // Nobody knows what is in a folder that cannot be read.
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return true;
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => waiting.push(entry.path()),
                Ok(kind) if kind.is_symlink() => {}
                _ => return true,
            }
        }
    }
    false
}
