//! Other repositories inside the folder of this one. Git only notes which
//! commit is open there. What is in them reaches no commit and no backup.

use std::path::{Path, PathBuf};

use super::Git;
use super::run::{Network, failure};
use crate::error::{EngineError, Result};
use crate::true_path::true_path;

impl Git {
    /// Other repositories somewhere in this folder, without submodules.
    pub async fn repositories_inside(&self) -> Result<Vec<String>> {
        let root = self.path().to_owned();
        let submodules = self.git_dir().await?.join("modules");
        let submodules = true_path(&submodules).unwrap_or(submodules);
        let found = tokio::task::spawn_blocking(move || others_in(&root, &submodules)).await;
        found.map_err(|error| EngineError::new("io_failed", error.to_string()))
    }

    /// Those that Git would note in a commit. It passes over the ignored ones,
    /// such as packages that were downloaded.
    pub async fn repositories_noted(&self) -> Result<Vec<String>> {
        let mut found = self.repositories_inside().await?;
        if found.is_empty() {
            return Ok(found);
        }
        // With this in front, no name looks like a pattern.
        let asked = |name: &String| format!("./{name}");
        let names: String = found.iter().map(|name| asked(name) + "\0").collect();
        let args = ["check-ignore", "-z", "--stdin"];
        let output = self
            .execute(&args, Some(names.as_bytes()), &[], Network::None)
            .await?;
        // One means that nothing is ignored.
        if !matches!(output.status.code(), Some(0 | 1)) {
            return Err(failure(&output));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let ignored: Vec<&str> = text.split('\0').collect();
        found.retain(|name| !ignored.contains(&asked(name).as_str()));
        Ok(found)
    }

    /// Those whose history is in their folder, with a slash. Git deletes or
    /// replaces them as a whole, and a backup only has the name of a commit. Asks
    /// Git instead of reading every folder, because agents run many commands.
    pub(super) async fn repositories_apart(&self) -> Result<Vec<String>> {
        let args = ["ls-files", "-z", "--others", "--exclude-standard"];
        let listed = String::from_utf8_lossy(&self.run(&args).await?).into_owned();
        // Of everything else that is new, Git names the files.
        let new = listed.split('\0').filter(|path| path.ends_with('/'));
        let mut found: Vec<String> = new.map(str::to_owned).collect();
        for one in self.noted_submodules().await? {
            if self.path().join(&one.path).join(".git").is_dir() {
                found.push(one.path + "/");
            }
        }
        Ok(found)
    }

    /// Those without a commit. There is nothing to note, so Git refuses to add
    /// anything at all while there is one.
    pub(super) async fn repositories_without_commit(&self) -> Result<Vec<String>> {
        let mut empty = Vec::new();
        for name in self.repositories_noted().await? {
            if Git::new(self.path().join(&name)).head().await.is_none() {
                empty.push(name);
            }
        }
        Ok(empty)
    }
}

/// Folders with a repository of their own. What is inside them is not looked at.
fn others_in(root: &Path, submodules: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut waiting = vec![root.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            // `file_type` does not follow links, so nothing outside is found.
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if !is_folder || entry.file_name() == ".git" {
                continue;
            }
            let place = entry.path();
            if place.join(".git").symlink_metadata().is_err() {
                waiting.push(place);
                continue;
            }
            let storage = own_storage(&place).and_then(|path| true_path(path).ok());
            if storage.is_some_and(|path| path.starts_with(submodules)) {
                continue;
            }
            let below = place.strip_prefix(root).unwrap_or(&place);
            let names = below.iter().map(|name| name.to_string_lossy());
            found.push(names.collect::<Vec<_>>().join("/"));
        }
    }
    found.sort();
    found
}

/// Where the repository of a folder is. A further folder and a submodule only
/// have a file that says it.
pub fn own_storage(folder: &Path) -> Option<PathBuf> {
    let own = folder.join(".git");
    if own.is_dir() {
        return Some(own);
    }
    let text = std::fs::read_to_string(&own).ok()?;
    Some(folder.join(text.strip_prefix("gitdir:")?.trim()))
}
