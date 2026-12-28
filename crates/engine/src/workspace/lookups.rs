//! What agents and the model behind "Ask AI" can look up in the history and on
//! the disk. Authors are named without their address.

use std::fmt::Write;

use owo_git_domain::prompt::limit;
use owo_git_domain::redact::{Masked, is_sensitive_path, without_addresses};
use owo_git_domain::storage::{Entry, readable};
use serde_json::json;

use super::Workspace;
use super::assistant::lines;
use super::tools::{Input, Tool, flag, number, text};
use crate::error::{EngineError, Result};
use crate::git::{Git, LogQuery, Target};

/// Characters of one answer. Whoever asks can go on where it ends.
pub(super) const MOST_CHARS: usize = 40_000;
const MOST_LINES: usize = 1_000;
const MOST_COMMITS: u32 = 50;
const MOST_FOLDERS: usize = 15;

pub(super) const COMMITS: Tool = Tool {
    name: "commits",
    about: "Finds commits, latest first, for example the last ones that changed a file. 50 at a time.",
    arguments: &[
        text(
            "words",
            "In the message; upper and lower case are the same",
            false,
        ),
        text("author", "Part of the name", false),
        text("since", "First day, such as 2026-12-01", false),
        text("until", "Last day", false),
        text(
            "path",
            "Only commits that changed this file or folder",
            false,
        ),
        flag("all_branches", "Not only the current branch"),
        number("skip", "How many to leave out, to go on with a long list"),
    ],
};

pub(super) const SHOW_COMMIT: Tool = Tool {
    name: "show_commit",
    about: "Shows a commit: who, when, the whole message with the reason, files and what it changed.",
    arguments: &[
        text("commit", "Id, branch or tag", true),
        text("path", "Only the change in this file", false),
    ],
};

pub(super) const LINE_HISTORY: Tool = Tool {
    name: "line_history",
    about: "Shows which commit last changed each line of a part of a file, by whom and when.",
    arguments: &[
        text("path", super::tools::PATH, true),
        number("first", "First line, counted from 1"),
        number("last", "Last line"),
    ],
};

pub(super) const DISK_USAGE: Tool = Tool {
    name: "disk_usage",
    about: "How much disk space the project takes up, where, and which folders can be built or downloaded again. \
            Takes seconds in large projects.",
    arguments: &[text("path", "Look into this folder", false)],
};

/// Lines `first` to `last` that were asked for, at most 1000.
pub(super) fn range(input: Input) -> (usize, usize) {
    let first = input.whole("first").unwrap_or(1).max(1);
    let last = input.whole("last").unwrap_or(usize::MAX);
    (first, last.min(first.saturating_add(MOST_LINES - 1)))
}

/// Without what looks like a token, and says how much is missing.
pub(super) fn safe(answer: &str) -> String {
    limit(&Masked::default().mask(answer), MOST_CHARS).0
}

impl Workspace {
    /// Answers one of the tools above, or `None` if it is another.
    pub(super) async fn look_into_records(
        &self,
        id: &str,
        git: &Git,
        name: &str,
        input: Input<'_>,
    ) -> Option<Result<String>> {
        let answer = match name {
            "commits" => commits(git, input).await,
            "show_commit" => show_commit(git, input).await,
            "line_history" => line_history(git, input).await,
            "disk_usage" => self.disk_usage(id, git, input.text("path")).await,
            _ => return None,
        };
        Some(answer.map(|answer| safe(&answer)))
    }

    async fn disk_usage(&self, id: &str, git: &Git, path: Option<&str>) -> Result<String> {
        let folder = match path {
            Some(path) => match git.model_path(path, Target::Storage).await {
                Err(error) if error.code == "bad_path" => {
                    return Err(EngineError::code("file_missing"));
                }
                result => result?,
            },
            None => String::new(),
        };
        let path = folder.as_str();
        let (view, level, again) = self.storage_facts(id, path).await?;
        let mut text = String::new();
        let place = if path.is_empty() { "The project" } else { path };
        let (size, files) = (readable(level.size), level.files);
        let _ = writeln!(
            text,
            "{place}: {size} in {files} files, counted at {}",
            view.counted_at
        );
        if path.is_empty() {
            let space = view.space;
            let kinds = [
                (space.tracked, "files of the project"),
                (space.history, "history of Git"),
                (space.ignored, "ignored by Git, mostly built or downloaded"),
                (space.new, "new, not in Git yet"),
            ];
            for (size, kind) in kinds {
                let _ = writeln!(text, "- {}: {kind}", readable(size));
            }
            if let Some(disk) = view.disk {
                let (free, size) = (readable(disk.free), readable(disk.size));
                let _ = writeln!(text, "Free on this disk: {free} of {size}");
            }
            let total = again.iter().map(|(_, size)| size).sum();
            let _ = writeln!(
                text,
                "\nCan usually be built or downloaded again: {}",
                readable(total)
            );
            for (path, size) in again.iter().take(MOST_FOLDERS) {
                let _ = writeln!(text, "- {}: {path}/", readable(*size));
            }
            if again.len() > MOST_FOLDERS {
                let _ = writeln!(text, "- and {} more folders", again.len() - MOST_FOLDERS);
            }
        }
        let _ = writeln!(text, "\nLargest in it:");
        for entry in &level.entries {
            let _ = writeln!(text, "- {}", line(entry));
        }
        if level.rest_files > 0 {
            let (size, files) = (readable(level.rest), level.rest_files);
            let _ = writeln!(text, "- {size}: {files} more files, not listed");
        }
        if !view.worktrees.is_empty() && path.is_empty() {
            let _ = writeln!(text, "\nFurther work trees, not in these numbers:");
            for tree in &view.worktrees {
                // The rest of the path only says where the user keeps things.
                let name = tree.path.rsplit(['/', '\\']).next().unwrap_or_default();
                let (size, ignored) = (readable(tree.size), readable(tree.ignored));
                let _ = writeln!(text, "- {size}: {name}, {ignored} of it ignored by Git");
            }
        }
        if view.skipped > 0 {
            let _ = writeln!(text, "\n{} folders could not be read.", view.skipped);
        }
        Ok(text)
    }
}

fn line(entry: &Entry) -> String {
    let slash = if entry.folder { "/" } else { "" };
    let what = format!("{}: {}{slash}", readable(entry.size), entry.name);
    match (entry.space.ignored, entry.space.new) {
        (0, 0) => what,
        (ignored, _) if ignored == entry.size => format!("{what}, ignored by Git"),
        (_, new) if new == entry.size => format!("{what}, not in Git yet"),
        (0, new) => format!("{what}, {} of it not in Git yet", readable(new)),
        (ignored, _) => format!("{what}, {} of it ignored by Git", readable(ignored)),
    }
}

async fn commits(git: &Git, input: Input<'_>) -> Result<String> {
    let owned = |name: &str| input.text(name).map(str::to_owned);
    let skip = input.whole("skip").unwrap_or(0);
    let all = input.flag("all_branches");
    let query = LogQuery {
        all,
        search: owned("words"),
        author: owned("author"),
        since: owned("since"),
        until: owned("until"),
        path: git
            .model_scope(input.text("path"), Target::History { all })
            .await?,
        limit: MOST_COMMITS,
        skip: u32::try_from(skip).map_err(|_| EngineError::new("bad_request", "skip"))?,
    };
    let (total, found) = tokio::try_join!(git.count_log(&query), git.log(&query))?;
    let shown = query.skip.saturating_add(found.len() as u32);
    let mut text = format!("{total} commits:\n{}", lines(&found).join("\n"));
    if shown < total && !found.is_empty() {
        let _ = write!(text, "\n[{} more. Go on with skip {shown}.]", total - shown);
    }
    Ok(without_addresses(&text))
}

async fn show_commit(git: &Git, input: Input<'_>) -> Result<String> {
    let (id, path) = (input.need("commit")?, input.text("path"));
    let detail = git.commit_detail(id).await?;
    let selected = match path {
        Some(path) => Some(git.model_path(path, Target::Changed(&detail.files)).await?),
        None => None,
    };
    let files = detail.files.iter();
    let (hidden, shown): (Vec<_>, Vec<_>) = files
        .filter(|file| selected.as_deref().is_none_or(|path| file.path == path))
        .map(|file| file.path.clone())
        .partition(|path| is_sensitive_path(path));
    let facts = json!({
        "id": detail.commit.id, "author": detail.commit.author, "date": detail.commit.date,
        "message": without_addresses(&detail.message), "files": detail.files, "not_shown": hidden,
    });
    let facts = serde_json::to_string_pretty(&facts).unwrap_or_default();
    let changes = git.commit_text(id, &shown).await?;
    Ok(format!("{facts}\n{changes}"))
}

async fn line_history(git: &Git, input: Input<'_>) -> Result<String> {
    let path = git.model_path(input.need("path")?, Target::File).await?;
    let (first, last) = range(input);
    let blame = git.blame(&path, None).await?;
    let end = blame.blocks.last();
    let total = end.map_or(0, |block| block.first + block.lines.len() - 1);
    if first > total || last < first {
        return Ok(format!("The file has only {total} lines."));
    }
    let more = if blame.cut { "more than " } else { "" };
    let mut text = format!("Lines {first} to {} of {more}{total}:\n", last.min(total));
    for block in blame.blocks {
        let lines = block.lines.iter().enumerate();
        let mut lines = lines
            .map(|(at, line)| (block.first + at, line))
            .filter(|(number, _)| (first..=last).contains(number))
            .peekable();
        if lines.peek().is_none() {
            continue;
        }
        let from = match &block.commit {
            Some(commit) => {
                let commit: String = commit.chars().take(9).collect();
                let subject = without_addresses(&block.subject);
                format!("{commit} {subject} ({}, {})", block.author, block.date)
            }
            None => "not committed yet".to_owned(),
        };
        let _ = writeln!(text, "[{from}]");
        for (number, line) in lines {
            let _ = writeln!(text, "{number}\t{line}");
        }
    }
    Ok(text)
}
