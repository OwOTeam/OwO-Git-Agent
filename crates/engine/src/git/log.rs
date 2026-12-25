//! The history: one page after the other, or what fits a description.

use owo_git_domain::diff::fingerprint;
use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::time::day_start;
use serde::Serialize;

use super::Git;
use super::past::ends;
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Default)]
pub struct LogQuery {
    /// All branches, remotes and tags instead of the current branch.
    pub all: bool,
    /// In the message.
    pub search: Option<String>,
    /// Part of the name of the author.
    pub author: Option<String>,
    /// Days such as `2026-12-24`, both included. They are about the commit,
    /// which can be later than its author.
    pub since: Option<String>,
    pub until: Option<String>,
    pub path: Option<String>,
    pub limit: u32,
    /// How many to leave out first.
    pub skip: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogPage {
    pub commits: Vec<Commit>,
    /// Pass it on to get the next page. `None` means this was the last one.
    pub next_cursor: Option<String>,
}

/// Words as a basic regular expression that finds just them.
fn literal(words: &str) -> String {
    let mut pattern = String::with_capacity(words.len());
    for letter in words.chars() {
        if matches!(letter, '\\' | '.' | '[' | '*' | '^' | '$') {
            pattern.push('\\');
        }
        pattern.push(letter);
    }
    pattern
}

impl LogQuery {
    /// Which commits, as arguments for `git log` and `git rev-list`.
    fn filter(&self) -> Result<Vec<String>> {
        let mut args = Vec::new();
        if let Some(words) = &self.search {
            args.push(format!("--grep={}", literal(words)));
        }
        if let Some(name) = &self.author {
            // Git compares with `Name <address>`. Only the name is meant.
            args.push(format!("--author={}[^<]*<", literal(name)));
        }
        if !args.is_empty() {
            args.extend(["--regexp-ignore-case", "--basic-regexp"].map(str::to_owned));
        }
        // Without a time, Git takes the present one of that day.
        let days = [
            ("since", "00:00:00", &self.since),
            ("until", "23:59:59", &self.until),
        ];
        for (option, time, day) in days {
            let Some(day) = day else { continue };
            day_start(day).ok_or_else(|| EngineError::new("bad_request", option))?;
            args.push(format!("--{option}={day}T{time}Z"));
        }
        args.extend(ends(self.all).iter().map(|end| (*end).to_owned()));
        args.push("--".to_owned());
        args.extend(self.path.clone());
        Ok(args)
    }
}

impl Git {
    /// One page of the history. A cursor names the branch tips it was made
    /// for: if one of them moved since, pages would overlap or leave a gap, so
    /// the caller has to start again.
    pub async fn log_page(&self, query: &LogQuery, cursor: Option<&str>) -> Result<LogPage> {
        let tips = self.tips(query.all).await?;
        let skip: u32 = match cursor.map(|cursor| cursor.split_once('.')) {
            None => 0,
            Some(Some((known, skip))) if known == tips => skip
                .parse()
                .map_err(|_| EngineError::new("bad_request", skip))?,
            Some(_) => return Err(EngineError::code("cursor_expired")),
        };
        // One more tells whether there is another page.
        let mut commits = self.read_log(query, skip, query.limit + 1).await?;
        let has_more = commits.len() > query.limit as usize;
        commits.truncate(query.limit as usize);
        Ok(LogPage {
            commits,
            next_cursor: has_more.then(|| format!("{tips}.{}", skip + query.limit)),
        })
    }

    /// Changes when a branch that is part of the history moves.
    pub async fn tips(&self, all: bool) -> Result<String> {
        let mut state = self.head().await.unwrap_or_default().into_bytes();
        if all {
            let args = [
                "for-each-ref",
                "--format=%(objectname)",
                "refs/heads",
                "refs/remotes",
                "refs/tags",
            ];
            state.extend(self.run(&args).await?);
        }
        Ok(fingerprint(&state))
    }

    pub async fn log(&self, query: &LogQuery) -> Result<Vec<Commit>> {
        self.read_log(query, query.skip, query.limit).await
    }

    /// How many commits there are, however many are asked for.
    pub async fn count_log(&self, query: &LogQuery) -> Result<u32> {
        if self.head().await.is_none() {
            return Ok(0);
        }
        let filter = query.filter()?;
        let filter: Vec<&str> = filter.iter().map(String::as_str).collect();
        self.count(&filter).await
    }

    async fn read_log(&self, query: &LogQuery, skip: u32, limit: u32) -> Result<Vec<Commit>> {
        let skip = format!("--skip={skip}");
        let limit = format!("--max-count={limit}");
        let mut args = vec!["log", "-z", "--date-order", LOG_FORMAT, &skip, &limit];
        let filter = query.filter()?;
        args.extend(filter.iter().map(String::as_str));
        match self.run(&args).await {
            Ok(output) => Ok(parse_log(&output)),
            // A repository without commits has a history: an empty one.
            Err(_) if self.head().await.is_none() => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// Commits in a range such as `main..HEAD`, newest first.
    pub(super) async fn range(&self, range: &str, path: &str, limit: u32) -> Result<Vec<Commit>> {
        let limit = format!("--max-count={limit}");
        let mut args = vec!["log", "-z", LOG_FORMAT, &limit, range, "--"];
        if !path.is_empty() {
            args.push(path);
        }
        Ok(parse_log(&self.run(&args).await?))
    }
}
