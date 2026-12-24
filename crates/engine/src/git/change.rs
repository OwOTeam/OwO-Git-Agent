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
        let file = self.inside(path)?;
        self.real_folder(path).await?;
        let info = tokio::fs::symlink_metadata(&file).await;
        // A link would lead the change to another file, maybe outside.
        if !info.is_ok_and(|info| info.is_file()) {
            return Err(EngineError::new("file_changed", path));
        }
        let content = tokio::fs::read(&file).await?;
        let edited = replace_lines(&content, first, old, new).map_err(|error| match error {
            EditError::NotText => EngineError::new("not_text", path),
            EditError::Outdated => EngineError::new("file_changed", path),
            EditError::BadLine => EngineError::new("bad_request", "a line contains a line break"),
        })?;
        if edited != content {
            tokio::fs::write(&file, edited).await?;
        }
        Ok(())
    }

    /// Adds a file to `.gitignore` at the top of the project. Only for files Git
    /// does not know yet: for others, the entry would have no effect.
    pub async fn ignore(&self, path: &str) -> Result<()> {
        self.inside(path)?;
        let known = self.run(&["ls-files", "-z", "--", path]).await?;
        if !known.is_empty() {
            return Err(EngineError::new("git_already_tracked", path));
        }
        let file = self.writable(".gitignore").await?;
        let mut text = match tokio::fs::read_to_string(&file).await {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error.into()),
        };
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&ignore_line(path));
        text.push('\n');
        tokio::fs::write(&file, text).await?;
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
        // All of them before the first change, so that nothing is half done.
        for path in untracked {
            self.inside(path)?;
            self.real_folder(path).await?;
        }
        if !tracked.is_empty() {
            self.backup_changes().await?;
            self.on_paths(&["restore", "--worktree", "--"], tracked)
                .await?;
        }
        if untracked.is_empty() {
            return Ok(None);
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
        Ok(Some(trash))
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

    async fn on_paths(&self, command: &[&str], paths: &[String]) -> Result<()> {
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

/// The line of `.gitignore` that means exactly this path.
fn ignore_line(path: &str) -> String {
    let mut line = String::from("/");
    for letter in path.chars() {
        if matches!(letter, '*' | '?' | '[' | '\\') {
            line.push('\\');
        }
        line.push(letter);
    }
    // Git ignores spaces at the end unless they are marked.
    if line.ends_with(' ') {
        line.pop();
        line.push_str("\\ ");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::ignore_line;

    #[test]
    fn ignores_one_path_and_nothing_else() {
        assert_eq!(ignore_line("a/b c.txt"), "/a/b c.txt");
        assert_eq!(ignore_line("a[1]*.txt"), "/a\\[1]\\*.txt");
        assert_eq!(ignore_line("x "), "/x\\ ");
    }
}
