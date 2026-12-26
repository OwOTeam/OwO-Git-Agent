//! Where a folder is, for a command that is typed in it.

use std::path::{Path, PathBuf};

use super::Git;
use crate::true_path::true_path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkPlace {
    /// The top folder of the work tree, or the folder itself without Git.
    pub root: PathBuf,
    /// The folder below it, with `/` at the end. Empty at the top.
    pub inside: String,
    /// The same for all work trees of a repository.
    pub repository: PathBuf,
    pub branch: Option<String>,
}

impl WorkPlace {
    /// The name people know the project by. A work tree often has another one.
    pub fn project(&self) -> String {
        let folder = match self.repository.file_name() {
            Some(name) if name == ".git" => self.repository.parent(),
            _ => Some(self.repository.as_path()),
        };
        let name = folder.and_then(Path::file_name).unwrap_or_default();
        let name = name.to_string_lossy();
        name.strip_suffix(".git").unwrap_or(&name).to_owned()
    }
}

impl Git {
    /// Never fails: heavy work is also done outside of repositories.
    pub async fn place(&self) -> WorkPlace {
        let args = ["rev-parse", "--show-toplevel", "--git-common-dir"];
        let lines = self.line(&args).await.unwrap_or_default();
        let Some((root, common)) = lines.split_once('\n') else {
            let root = true_path(&self.path).unwrap_or_else(|_| self.path.clone());
            return WorkPlace {
                repository: root.clone(),
                root,
                inside: String::new(),
                branch: None,
            };
        };
        let common = self.path.join(common);
        let known = |line: String| Some(line).filter(|line| !line.is_empty());
        let branch = ["symbolic-ref", "--quiet", "--short", "HEAD"];
        WorkPlace {
            root: root.into(),
            inside: self
                .line(&["rev-parse", "--show-prefix"])
                .await
                .unwrap_or_default(),
            repository: true_path(&common).unwrap_or(common),
            branch: self.line(&branch).await.ok().and_then(known),
        }
    }
}
