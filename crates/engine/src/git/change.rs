//! Staging, discarding and committing.

use std::path::PathBuf;

use owo_git_domain::edit::{EditError, replace_lines};

use super::Git;
use crate::error::{EngineError, Result};

impl Git {
    pub async fn stage(&self, paths: &[String]) -> Result<()> {
        self.on_paths(&["add", "--all", "--"], paths).await
    }

    pub async fn unstage(&self, paths: &[String]) -> Result<()> {
        if self.head().await.is_none() {
            // Nothing to go back to before the first commit.
            return self
                .on_paths(&["rm", "--cached", "-r", "--quiet", "--"], paths)
                .await;
        }
        self.on_paths(&["restore", "--staged", "--"], paths).await
    }

    /// Stages or unstages one hunk. `fingerprint` comes from the difference
    /// the user looked at; if the file changed since, nothing happens.
    pub async fn apply_hunk(&self, path: &str, fingerprint: &str, unstage: bool) -> Result<()> {
        let diff = self.file_diff(path, unstage, false).await?;
        let patch = diff
            .patch_for(fingerprint)
            .ok_or_else(|| EngineError::code("git_outdated_view"))?;
        let mut args = vec!["apply", "--cached", "--whitespace=nowarn"];
        if unstage {
            args.push("--reverse");
        }
        args.push("-");
        self.run_with_input(&args, &patch).await?;
        Ok(())
    }

    /// Replaces lines of a file in the working folder. `old` is what the user
    /// saw there; if something else is there by now, nothing happens. The same
    /// call with `old` and `new` exchanged takes the change back.
    pub async fn edit_lines(
        &self,
        path: &str,
        first: usize,
        old: &[String],
        new: &[String],
    ) -> Result<()> {
        self.edit_if(path, |_| true, first, old, new).await
    }

    /// The same, but only if the whole file still says `text`: another line
    /// like this one can have come in its place.
    pub async fn edit_unchanged(
        &self,
        path: &str,
        text: &str,
        first: usize,
        old: &[String],
        new: &[String],
    ) -> Result<()> {
        let is_same = |content: &[u8]| content == text.as_bytes();
        self.edit_if(path, is_same, first, old, new).await
    }

    async fn edit_if(
        &self,
        path: &str,
        fits: impl Fn(&[u8]) -> bool,
        first: usize,
        old: &[String],
        new: &[String],
    ) -> Result<()> {
        let file = self.inside(path)?;
        self.real_folder(path).await?;
        let info = tokio::fs::symlink_metadata(&file).await;
        // A link would lead the change to another file, maybe outside.
        if !info.is_ok_and(|info| info.is_file()) {
            return Err(EngineError::new("file_changed", path));
        }
        let content = tokio::fs::read(&file).await?;
        if !fits(&content) {
            return Err(EngineError::new("file_changed", path));
        }
        let edited = replace_lines(&content, first, old, new).map_err(|error| match error {
            EditError::NotText => EngineError::new("not_text", path),
            EditError::Outdated => EngineError::new("file_changed", path),
            EditError::BadLine => EngineError::new("bad_request", "a line contains a line break"),
        })?;
        if edited != content {
            self.write_file(file, edited).await?;
        }
        Ok(())
    }

    /// Throws away changes in the working folder, but keeps a way back:
    /// tracked files go into a backup, untracked files into a folder inside
    /// `.git`. Returns that folder if something was moved there.
    pub async fn discard(
        &self,
        tracked: &[String],
        untracked: &[String],
    ) -> Result<Option<PathBuf>> {
        Ok(self.discard_with_backup(tracked, untracked).await?.0)
    }

    /// The caller needs this exact backup, even if another discard follows.
    pub async fn discard_with_backup(
        &self,
        tracked: &[String],
        untracked: &[String],
    ) -> Result<(Option<PathBuf>, Option<String>)> {
        // All of them before the first change, so that nothing is half done.
        for path in untracked {
            self.inside(path)?;
            self.real_folder(path).await?;
        }
        let mut backup = None;
        if !tracked.is_empty() {
            backup = Some(self.save_discard(tracked).await?);
            self.on_paths(&["restore", "--worktree", "--"], tracked)
                .await?;
        }
        if untracked.is_empty() {
            return Ok((None, backup));
        }
        let trash = self
            .git_dir()
            .await?
            .join("owo-trash")
            .join(super::backup::timestamp().to_string());
        for path in untracked {
            let source = self.inside(path)?;
            let target = trash.join(path);
            if let Some(parent) = target.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::rename(&source, &target).await?;
        }
        Ok((Some(trash), backup))
    }

    /// Commits what is staged. Hooks and signing run as usual.
    pub async fn commit(&self, message: &str, amend: bool) -> Result<String> {
        if message.trim().is_empty() {
            return Err(EngineError::code("empty_message"));
        }
        let mut args = vec!["commit", "--quiet", "--file=-"];
        if amend {
            self.backup("amend").await?;
            args.push("--amend");
        }
        self.run_with_input(&args, message.as_bytes()).await?;
        self.resolve("HEAD").await
    }

    pub(super) async fn on_paths(&self, command: &[&str], paths: &[String]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        // In pieces, because the length of a command line is limited.
        for part in paths.chunks(200) {
            let mut args = command.to_vec();
            args.extend(part.iter().map(String::as_str));
            self.run(&args).await?;
        }
        Ok(())
    }
}
