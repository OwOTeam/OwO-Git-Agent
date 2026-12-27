//! Which repository a command is about, and where in it the command runs.

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{parts, places};

use super::Wish;
use crate::git::Git;
use crate::git::inner::own_storage;
use crate::git::run::base_command;
use crate::git::worktree::{shared_by, shared_storage};
use crate::true_path::true_path;

/// For an agent whose command names the storage and not the project.
pub const ONLY_IN_A_FOLDER: &str = "This names the storage of the project instead of one of its \
    folders, so nobody could see beforehand what it does. Run the command in the folder of the \
    project that it is about, without `--git-dir` and `--work-tree`.";

#[derive(Debug, Clone)]
pub enum About {
    /// This folder of the project. The path begins at its top.
    Here(PathBuf),
    /// The same project in another folder. What is not committed there is as
    /// much the user's as it is here.
    Beside(Git),
    /// The project, but not one of its folders together with the storage that
    /// belongs to it. What changes then can be neither shown nor saved.
    Storage,
    /// Another repository, or none. A submodule is one, too.
    Elsewhere,
    /// Git does not say it: it does not start, or cannot open what is there.
    Unknown,
}

impl Git {
    pub async fn about(&self, wish: &Wish) -> About {
        let options = parts(&wish.args).map_or(&[][..], |parts| parts.options);
        let mut command = base_command(Some(&wish.folder));
        command.args(places(options));
        // The first answer is there, even if a folder cannot be named.
        command.args(["rev-parse", "--absolute-git-dir"]);
        command.args(["--show-toplevel", "--show-prefix"]);
        let Ok(output) = command.output().await else {
            return About::Unknown;
        };
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let mut lines = text.lines();
        let Some(storage) = lines.next() else {
            let why = String::from_utf8_lossy(&output.stderr);
            return match why.contains("not a git repository") {
                true => About::Elsewhere,
                false => About::Unknown,
            };
        };
        let (top, inside) = (lines.next(), lines.next().unwrap_or_default());
        let about = self.compared(storage, top, inside);
        about.unwrap_or(About::Unknown)
    }

    fn compared(&self, storage: &str, top: Option<&str>, inside: &str) -> Option<About> {
        let storage = true_path(storage).ok()?;
        let shared = shared_by(&storage)?;
        // The folder of the project can be gone.
        let Some(own) = shared_storage(self.path()) else {
            return Some(About::Elsewhere);
        };
        let top = top.and_then(|top| true_path(top).ok());
        let belongs = |top: &PathBuf| {
            let its = own_storage(top).and_then(|its| true_path(its).ok());
            its.as_ref() == Some(&storage)
        };
        Some(match top.filter(belongs) {
            Some(_) if shared != own => About::Elsewhere,
            Some(top) if top == true_path(self.path()).ok()? => About::Here(inside.into()),
            Some(top) => About::Beside(Git::new(top)),
            None if shared.starts_with(&own) => About::Storage,
            None => About::Elsewhere,
        })
    }

    /// Where a command runs. `None` if it is not about this folder.
    pub async fn folder_of(&self, wish: &Wish) -> Option<PathBuf> {
        Some(self.path().join(self.inside_of(wish).await?))
    }

    /// The same from the top of this folder.
    pub(super) async fn inside_of(&self, wish: &Wish) -> Option<PathBuf> {
        match self.about(wish).await {
            About::Here(inside) => Some(inside),
            _ => None,
        }
    }
}

/// Whether the storage of a repository has nothing to do with the project in
/// `folder`. The history of a submodule belongs to it. Reads only a few small
/// files, and in doubt says no.
pub fn is_apart(folder: &Path, storage: &Path) -> bool {
    let shared = true_path(storage).ok().and_then(|it| shared_by(&it));
    match (shared, shared_storage(folder)) {
        (Some(shared), Some(own)) => !shared.starts_with(&own),
        _ => false,
    }
}
