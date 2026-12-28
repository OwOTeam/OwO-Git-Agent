//! Looks into the files for the model behind "Ask AI", and carries out what the
//! user agreed to.

use std::path::Path;

use std::time::Duration;

use owo_git_domain::diff::{FileDiff, parse_diff};
use owo_git_domain::redact::is_sensitive_path;

use super::inspect::DIFF_OPTIONS;
use super::run::Network;
use super::{Git, Target};
use crate::error::{EngineError, Result};

/// A search that takes longer finds too much anyway.
const TIMEOUT: Duration = Duration::from_secs(20);
const MOST_BYTES: u64 = 4_000_000;
const MOST_FOUND: usize = 200;
const SHOWN_LETTERS: usize = 300;
const ARRIVED: &str = "The connection was cut off, but the server has everything.";

/// Lines of a file, with their numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    /// The spelling Git knows, from the project root.
    pub path: String,
    pub text: String,
    /// Lines of the whole file.
    pub total: usize,
}

/// The difference of two texts that are not in a repository.
pub async fn compare_texts(path: &str, old: &str, new: &str) -> Result<FileDiff> {
    let folder = tempfile::tempdir()?;
    let git = Git::new(folder.path());
    tokio::fs::write(folder.path().join("old"), old).await?;
    tokio::fs::write(folder.path().join("new"), new).await?;
    let mut args = vec!["diff", "--no-index"];
    args.extend(DIFF_OPTIONS);
    args.extend(["--", "old", "new"]);
    let output = git.execute(&args, None, &[], Network::None).await?;
    // One means that they differ.
    if !matches!(output.status.code(), Some(0 | 1)) {
        let text = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(EngineError::new("git_failed", text));
    }
    Ok(parse_diff(path, &output.stdout))
}

impl Git {
    /// Reads lines of a file that belongs to the project. What Git ignores does
    /// not, and is often private.
    pub async fn excerpt(&self, path: &str, first: usize, last: usize) -> Result<Excerpt> {
        let path = self.model_path(path, Target::File).await?;
        let file = self.writable(&path).await?;
        if tokio::fs::metadata(&file).await?.len() > MOST_BYTES {
            return Err(EngineError::new("too_large", "The read limit is 4 MB."));
        }
        let bytes = tokio::fs::read(&file).await?;
        if bytes.contains(&0) {
            return Err(EngineError::new(
                "not_text",
                "The file contains binary data.",
            ));
        }
        let content = String::from_utf8_lossy(&bytes);
        let mut text = String::new();
        let mut total = 0;
        for line in content.lines() {
            total += 1;
            if (first..=last).contains(&total) {
                text.push_str(&format!("{total}\t{line}\n"));
            }
        }
        if first > total || last < first {
            return Err(EngineError::new(
                "bad_request",
                format!("The file has {total} lines. Choose a valid line range."),
            ));
        }
        Ok(Excerpt { path, text, total })
    }

    /// Lines that contain the words, as `path:number:line`. The second value is
    /// true if there are more.
    pub async fn search(
        &self,
        words: &str,
        path: Option<&str>,
        pattern: bool,
    ) -> Result<(Vec<String>, bool)> {
        let kind = if pattern { "-E" } else { "-F" };
        let mut args = vec![
            "grep",
            "-z",
            "-n",
            "-I",
            "-i",
            "--no-color",
            "--no-textconv",
            "--untracked",
            "--full-name",
            "--max-count=50",
            kind,
            "-e",
            words,
        ];
        let scope = self.model_scope(path, Target::FileOrFolder).await?;
        if let Some(path) = scope.as_deref() {
            args.extend(["--", path]);
        }
        let search = self.execute(&args, None, &[], Network::None);
        let output = tokio::time::timeout(TIMEOUT, search).await;
        let output = output.map_err(|_| EngineError::new("git_timeout", "grep"))??;
        // One means that nothing was found.
        if !matches!(output.status.code(), Some(0 | 1)) {
            let text = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(EngineError::new("git_failed", text));
        }
        // With -z, even names containing colons, quotes or newlines reach
        // the sensitive-path check in full, without Git's quoting.
        let text = String::from_utf8_lossy(&output.stdout);
        let mut rest = text.as_ref();
        let mut found = Vec::new();
        while let Some((name, tail)) = rest.split_once('\0') {
            let Some((number, tail)) = tail.split_once('\0') else {
                break;
            };
            let (line, next) = tail.split_once('\n').unwrap_or((tail, ""));
            rest = next;
            if !is_sensitive_path(name) {
                let shown = format!("{name}:{number}:{line}");
                found.push(shown.chars().take(SHOWN_LETTERS).collect());
                if found.len() > MOST_FOUND {
                    break;
                }
            }
        }
        let more = found.len() > MOST_FOUND;
        found.truncate(MOST_FOUND);
        Ok((found, more))
    }

    /// What a commit changed in these files, as text.
    pub async fn commit_text(&self, revision: &str, paths: &[String]) -> Result<String> {
        if paths.is_empty() {
            return Ok(String::new());
        }
        let id = self.resolve(revision).await?;
        // A merge is compared with its first parent, like in the interface.
        let mut args = vec!["show", "--first-parent", "-m", "--format="];
        args.extend(DIFF_OPTIONS);
        args.extend([id.as_str(), "--"]);
        args.extend(paths.iter().map(String::as_str));
        Ok(String::from_utf8_lossy(&self.run(&args).await?).into_owned())
    }

    /// Carries out a command that `proposal::check` allows. Returns whether Git
    /// was content, and what it said.
    /// `folder` is where it runs, and where paths begin.
    pub async fn carry_out(&self, folder: &Path, args: &[String]) -> Result<(bool, String)> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let place = self.below(folder);
        let output = match words.first() {
            // As in the preview the user has agreed to.
            Some(&"push") => match place.deliver(&args[1..]).await? {
                Some(output) => output,
                None => return Ok((true, ARRIVED.to_owned())),
            },
            Some(&("fetch" | "pull")) => {
                let network = Network::Foreground;
                place.execute(&words, None, &[], network).await?
            }
            _ => place.execute(&words, None, &[], Network::None).await?,
        };
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        Ok((output.status.success(), text.trim().to_owned()))
    }
}
