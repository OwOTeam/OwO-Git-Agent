//! Files of the working folder: listing, creating, renaming, deleting, and a
//! commit that contains one folder only.

use std::path::{Path, PathBuf};

use owo_git_domain::storage::Kinds;
use tokio::io::AsyncWriteExt;

use super::Git;
use crate::error::{EngineError, Result};

impl Git {
    /// Files that Git tracks or would track. The second value is true if there
    /// are more than `limit`.
    pub async fn files(&self, folder: &str, limit: usize) -> Result<(Vec<String>, bool)> {
        let output = self.file_names(folder).await?;
        Ok(self.still_there(&output, limit, |_| true))
    }

    /// What Git knows about, with a zero after each name. Some of it may have
    /// been deleted.
    pub async fn file_names(&self, folder: &str) -> Result<Vec<u8>> {
        let mut args = vec![
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--deduplicate",
        ];
        if !folder.is_empty() {
            self.inside(folder)?;
            args.extend(["--", folder]);
        }
        self.run(&args).await
    }

    /// Only the files that are wanted, by their path. The others do not count
    /// for the limit, and nobody looks whether they are still there. This asks
    /// the disk for every one, so many of them take a while.
    pub fn still_there(
        &self,
        names: &[u8],
        limit: usize,
        wanted: impl Fn(&str) -> bool,
    ) -> (Vec<String>, bool) {
        let text = String::from_utf8_lossy(names);
        let mut names: Vec<String> = Vec::new();
        let all = text.split('\0').filter(|name| !name.is_empty());
        for name in all.filter(|name| wanted(name)) {
            // Deleted files are still tracked; submodules are folders.
            let info = self.path().join(name).symlink_metadata();
            if !info.is_ok_and(|info| info.is_file()) {
                continue;
            }
            if names.len() == limit {
                return (names, true);
            }
            names.push(name.to_owned());
        }
        names.sort_by_key(|name| name.to_lowercase());
        (names, false)
    }

    /// Which files are ignored and which are new. Everything else is tracked.
    pub async fn kinds(&self) -> Result<Kinds> {
        let list = [
            "ls-files",
            "-z",
            "--others",
            "--exclude-standard",
            "--directory",
        ];
        let new = self.run(&list).await?;
        let ignored = self.run(&[&list[..], &["--ignored"]].concat()).await?;
        let text = |output: Vec<u8>| String::from_utf8_lossy(&output).into_owned();
        Ok(Kinds::parse(&text(ignored), &text(new)))
    }

    /// Never replaces a file that is already there.
    pub async fn create_file(&self, path: &str, text: &str) -> Result<()> {
        let file = self.inside(path)?;
        self.real_folder(path).await?;
        if let Some(folder) = file.parent() {
            tokio::fs::create_dir_all(folder).await?;
        }
        let mut options = tokio::fs::OpenOptions::new();
        let opened = options.write(true).create_new(true).open(&file).await;
        let mut file = opened.map_err(|error| match error.kind() {
            std::io::ErrorKind::AlreadyExists => EngineError::new("git_exists", path),
            _ => error.into(),
        })?;
        file.write_all(text.as_bytes()).await?;
        file.flush().await?;
        Ok(())
    }

    pub async fn rename_file(&self, from: &str, to: &str) -> Result<()> {
        let (source, target) = (self.inside(from)?, self.inside(to)?);
        self.real_folder(from).await?;
        self.real_folder(to).await?;
        if !is_file(&source).await {
            return Err(EngineError::new("file_missing", from));
        }
        if tokio::fs::symlink_metadata(&target).await.is_ok() {
            return Err(EngineError::new("git_exists", to));
        }
        if let Some(folder) = target.parent() {
            tokio::fs::create_dir_all(folder).await?;
        }
        tokio::fs::rename(&source, &target).await?;
        Ok(())
    }

    /// Deletes a file only if it still contains what the user saw.
    pub async fn delete_file(&self, path: &str, seen: &str) -> Result<()> {
        let file = self.inside(path)?;
        self.real_folder(path).await?;
        if !is_file(&file).await {
            return Err(EngineError::new("file_missing", path));
        }
        if tokio::fs::read(&file).await? != seen.as_bytes() {
            return Err(EngineError::new("file_changed", path));
        }
        tokio::fs::remove_file(&file).await?;
        Ok(())
    }

    /// Commits everything inside a folder, or one file, and leaves other staged
    /// changes as they are. The empty name is the whole project.
    pub async fn commit_folder(&self, folder: &str, message: &str) -> Result<String> {
        if message.trim().is_empty() {
            return Err(EngineError::code("empty_message"));
        }
        // Git refuses a commit of some paths in the middle of a merge.
        if self.operation().await?.is_some() {
            return Err(EngineError::code("operation_running"));
        }
        if self.changed_in(folder).await?.is_empty() {
            return Err(EngineError::code("git_nothing_to_commit"));
        }
        let place = if folder.is_empty() { "." } else { folder };
        self.run(&["add", "--all", "--", place]).await?;
        let args = ["commit", "--quiet", "--file=-", "--only", "--", place];
        self.run_with_input(&args, message.as_bytes()).await?;
        self.resolve("HEAD").await
    }

    /// Paths below a folder that differ from the last commit. For a file, only
    /// itself.
    pub async fn changed_in(&self, folder: &str) -> Result<Vec<String>> {
        let status = self.status().await?;
        let start = format!("{folder}/");
        let mut paths: Vec<String> = status
            .staged
            .iter()
            .chain(&status.unstaged)
            .flat_map(|file| [Some(&file.path), file.old_path.as_ref()])
            .flatten()
            .filter(|path| folder.is_empty() || *path == folder || path.starts_with(&start))
            .cloned()
            .collect();
        paths.sort();
        paths.dedup();
        Ok(paths)
    }

    /// Whether there is a file inside the project, and no link leads to it.
    pub async fn has_file(&self, path: &str) -> bool {
        match self.writable(path).await {
            Ok(file) => is_file(&file).await,
            Err(_) => false,
        }
    }

    /// Where to write a file of the project. A link in its place could lead the
    /// change to a file outside.
    pub(super) async fn writable(&self, path: &str) -> Result<PathBuf> {
        let file = self.inside(path)?;
        self.real_folder(path).await?;
        match tokio::fs::symlink_metadata(&file).await {
            Ok(info) if !info.is_file() => Err(EngineError::new("bad_path", path)),
            _ => Ok(file),
        }
    }

    /// Refuses paths that lead through a link, maybe out of the project.
    pub(super) async fn real_folder(&self, path: &str) -> Result<()> {
        let mut place = self.path().to_path_buf();
        let parent = Path::new(path).parent().unwrap_or(Path::new(""));
        for part in parent.components() {
            place.push(part);
            match tokio::fs::symlink_metadata(&place).await {
                Ok(info) if info.is_dir() => {}
                Ok(_) => return Err(EngineError::new("bad_path", path)),
                Err(_) => break,
            }
        }
        Ok(())
    }
}

async fn is_file(path: &Path) -> bool {
    let info = tokio::fs::symlink_metadata(path).await;
    info.is_ok_and(|info| info.is_file())
}
