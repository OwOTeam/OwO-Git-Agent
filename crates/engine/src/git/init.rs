//! Making a repository of a folder.

use std::path::{Path, PathBuf};

use super::Git;
use super::ignore::read_rules;
use crate::error::{EngineError, Result};

/// What Git finds in or around a folder.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Around {
    Nothing,
    /// Top folder of the repository it is, or is in.
    Repository(PathBuf),
    /// A repository without files, or the inside of a `.git`.
    Storage,
}

impl Git {
    pub(crate) async fn surroundings(&self) -> Result<Around> {
        match self.root().await {
            Ok(root) => Ok(Around::Repository(root)),
            Err(error) if error.code == "git_not_a_repository" => Ok(Around::Nothing),
            Err(error) => match self.git_dir().await {
                Ok(_) => Ok(Around::Storage),
                Err(_) => Err(error),
            },
        }
    }

    /// Whether the rules of this repository leave the folder out.
    pub(crate) async fn leaves_out(&self, folder: &Path) -> Result<bool> {
        let Ok(within) = folder.strip_prefix(self.path()) else {
            return Ok(false);
        };
        // Rules are written with slashes on every system. The one at the end
        // says that it is a folder.
        let mut path = String::new();
        for part in within {
            path.push_str(&part.to_string_lossy());
            path.push('/');
        }
        Ok(self.ignore_reason(&path).await?.is_some())
    }

    /// What Git itself would call the first branch, or `main`. Git reads no
    /// settings in a folder with a broken `.git`, and the user can change it anyway.
    pub(crate) async fn first_branch(&self) -> String {
        let own = self.config("init.defaultBranch").await;
        own.ok().flatten().unwrap_or_else(|| "main".to_owned())
    }

    /// `git init`. Adds a folder `.git` and touches nothing else.
    pub(crate) async fn init(&self, branch: &str) -> Result<()> {
        self.check_new_name(branch).await?;
        let branch = format!("--initial-branch={branch}");
        self.run(&["init", "--quiet", &branch]).await?;
        Ok(())
    }

    /// Takes back `init`, right after it.
    pub(crate) async fn take_back_init(&self) -> Result<()> {
        tokio::fs::remove_dir_all(self.path().join(".git"))
            .await
            .map_err(EngineError::from)
    }

    /// The rules at the top of the project. Empty if there are none yet.
    pub(crate) async fn project_rules(&self) -> Result<String> {
        let rules = read_rules(&self.path().join(".gitignore")).await?;
        Ok(rules.unwrap_or_default())
    }
}
