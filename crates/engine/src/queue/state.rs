//! Tells whether a command would do exactly the same again.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use owo_git_domain::queue::matters;

use super::{Line, Request, tools};
use crate::git::Git;
use crate::keyed::digest;

impl Line {
    /// Stands for everything known that can change the result: the commit, the
    /// program and the environment. `None` if something is not committed, or
    /// without Git: then nobody can say later what it was.
    ///
    /// What Git ignores is not in it, such as an `.env` file.
    pub(super) async fn state(&self, request: &Request) -> Option<String> {
        let status = Git::new(&request.folder).status().await.ok()?;
        let commit = status.head.as_ref()?;
        if status.changed_files() > 0 {
            return None;
        }
        let program = located(request.words.first()?, &request.folder);
        let file = std::fs::metadata(&program).ok();
        let changed = file.as_ref().and_then(|file| file.modified().ok());
        let file = format!("{:?} {changed:?}", file.map(|file| file.len()));
        // `rustup update` changes what `cargo` does and not where it is.
        let versions = tools::versions(request).await?;
        let all = std::env::vars_os();
        let mut known: Vec<_> = all
            .filter(|(name, _)| matters(&name.to_string_lossy()))
            .collect();
        known.sort();
        let mut parts = vec![
            commit.as_bytes(),
            program.as_os_str().as_encoded_bytes(),
            file.as_bytes(),
            versions.as_bytes(),
        ];
        for (name, value) in &known {
            parts.extend([name.as_encoded_bytes(), value.as_encoded_bytes()]);
        }
        Some(digest(&self.key().ok()?, &parts))
    }
}

/// The file that a word starts. Every environment of Python has its own.
fn located(word: &OsStr, folder: &Path) -> PathBuf {
    let word = PathBuf::from(super::program(word));
    if word.components().count() > 1 {
        return folder.join(word);
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let mut files = std::env::split_paths(&paths).map(|at| at.join(&word));
    files.find(|file| file.is_file()).unwrap_or(word)
}
