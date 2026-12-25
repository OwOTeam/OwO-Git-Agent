//! Looks for secrets in all commits there are, a part at a time. Only reads,
//! and never contacts a remote for it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{self, Write};
use std::ops::Range;

use owo_git_domain::secrets::{Found, PatchReader};

use super::Git;
use super::screen::PATCH;
use super::signature::check_ids;
use crate::error::Result;

/// Small enough that the findings in one piece fit into a report.
const PIECE: usize = 8 * 1024;
/// More text than this in one file is data.
const MOST_BYTES: u64 = 5_000_000;

/// The commits that are reachable from `from` and not from `without`.
#[derive(Debug, Clone, Copy)]
pub struct Reachable<'a> {
    pub from: &'a [String],
    pub without: &'a [String],
}

impl Reachable<'_> {
    fn lines(self) -> Vec<u8> {
        let from = self.from.iter().map(|id| format!("{id}\n"));
        let without = self.without.iter().map(|id| format!("^{id}\n"));
        from.chain(without).collect::<String>().into_bytes()
    }
}

/// Hands on what it finds and forgets it, because a history can be very long.
struct Sink<F> {
    reader: PatchReader,
    each: F,
}

impl<F: FnMut(Found)> Write for Sink<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for piece in bytes.chunks(PIECE) {
            self.reader.read(piece);
            self.reader.take().into_iter().for_each(&mut self.each);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Git {
    /// The last commits of all branches, also those of remotes, of tags and of
    /// what is put aside. Everything else can be reached from there.
    pub async fn ends(&self) -> Result<Vec<String>> {
        let format = "--format=%(objecttype) %(objectname) %(*objecttype) %(*objectname)";
        let args = [
            "for-each-ref",
            format,
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ];
        let named = self.run(&args).await?;
        let stashes = self.run(&["stash", "list", "--format=commit %H"]).await?;
        let mut ends: BTreeSet<String> = self.head().await.into_iter().collect();
        for text in [named, stashes] {
            for line in String::from_utf8_lossy(&text).lines() {
                let words: Vec<&str> = line.split(' ').collect();
                // A tag can also stand for a single file.
                let commit = words.chunks(2).find(|pair| pair[0] == "commit");
                ends.extend(
                    commit
                        .and_then(|pair| pair.get(1))
                        .map(|id| (*id).to_owned()),
                );
            }
        }
        Ok(ends.into_iter().collect())
    }

    /// The last commits of the branches of one remote.
    pub async fn ends_on(&self, remote: &str) -> Result<Vec<String>> {
        let place = format!("refs/remotes/{remote}/");
        let args = ["for-each-ref", "--format=%(objectname)", &place];
        let text = self.run(&args).await?;
        let ids: BTreeSet<&str> = std::str::from_utf8(&text).unwrap_or("").lines().collect();
        Ok(ids.into_iter().map(str::to_owned).collect())
    }

    /// Where a clone without the older commits ends. Empty if all are here.
    pub async fn cut_at(&self) -> Result<String> {
        let path = self.line(&["rev-parse", "--git-path", "shallow"]).await?;
        match tokio::fs::read_to_string(self.path().join(path)).await {
            Ok(text) => Ok(text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn count_commits(&self, these: Reachable<'_>) -> Result<usize> {
        let args = ["rev-list", "--count", "--ignore-missing", "--stdin"];
        let count = self.run_with_input(&args, &these.lines()).await?;
        let count = String::from_utf8_lossy(&count);
        Ok(count.trim().parse().unwrap_or(0))
    }

    /// Looks at a part of these commits, counted from the newest. Returns the
    /// files with settings that are no text.
    pub async fn screen_commits(
        &self,
        these: Reachable<'_>,
        part: Range<usize>,
        each: impl FnMut(Found) + Send,
    ) -> Result<Vec<String>> {
        let skip = format!("--skip={}", part.start);
        let count = format!("--max-count={}", part.len());
        // A merge can have lines that neither side had.
        let which = ["--diff-merges=remerge", &skip, &count];
        self.screen_part(&which, these, each).await
    }

    /// Merges of more than two branches, which Git cannot do again. What was put
    /// aside with new files is one of them.
    pub async fn screen_large_merges(
        &self,
        these: Reachable<'_>,
        each: impl FnMut(Found) + Send,
    ) -> Result<Vec<String>> {
        let which = ["--diff-merges=first-parent", "--min-parents=3"];
        self.screen_part(&which, these, each).await
    }

    async fn screen_part(
        &self,
        which: &[&str],
        these: Reachable<'_>,
        each: impl FnMut(Found) + Send,
    ) -> Result<Vec<String>> {
        let mut args = vec!["log", "--no-show-signature", "--format=%x00%H"];
        args.extend(PATCH);
        args.extend(which);
        args.extend(["--ignore-missing", "--stdin"]);
        let mut sink = Sink {
            reader: PatchReader::default(),
            each,
        };
        // Whatever is not here is not worth a surprise on the network.
        let git = Git::cut_off(self.path());
        git.stream(&args, Some(&these.lines()), &mut sink).await?;
        let report = sink.reader.finish();
        report.found.into_iter().for_each(&mut sink.each);
        Ok(report.unread)
    }

    /// Those of the commits that still exist here.
    pub async fn existing(&self, commits: &[String]) -> Result<Vec<String>> {
        check_ids(commits)?;
        let args = ["cat-file", "--batch-check=%(objecttype) %(objectname)"];
        let input = commits.join("\n") + "\n";
        let text = self.run_with_input(&args, input.as_bytes()).await?;
        let lines = String::from_utf8_lossy(&text);
        let found = lines
            .lines()
            .filter_map(|line| line.strip_prefix("commit "));
        Ok(found.map(str::to_owned).collect())
    }

    /// The full ids of commits that somebody named by their beginning. Whatever
    /// is not here, or fits several, is left out.
    pub async fn full_ids(&self, short: &[String]) -> Result<HashMap<String, String>> {
        let is_id = |id: &&String| id.bytes().all(|byte| byte.is_ascii_hexdigit());
        let short: Vec<&String> = short.iter().filter(is_id).collect();
        if short.is_empty() {
            return Ok(HashMap::new());
        }
        let input: String = short
            .iter()
            .map(|id| format!("{id}^{{commit}}\n"))
            .collect();
        let args = ["cat-file", "--batch-check=%(objectname)"];
        let text = self.run_with_input(&args, input.as_bytes()).await?;
        // One line for each, and more words if there is a problem with it.
        let text = String::from_utf8_lossy(&text);
        let full = text.lines().map(|line| {
            let is_id = line.len() >= 40 && line.bytes().all(|byte| byte.is_ascii_hexdigit());
            is_id.then(|| line.to_owned())
        });
        let pairs = short.into_iter().zip(full);
        Ok(pairs
            .filter_map(|(id, full)| Some((id.clone(), full?)))
            .collect())
    }

    /// Those of the commits that can be reached from one of `ends`.
    pub async fn within(&self, commits: &[String], ends: &[String]) -> Result<HashSet<String>> {
        let mut commits = self.existing(commits).await?;
        if commits.is_empty() || ends.is_empty() {
            return Ok(HashSet::new());
        }
        let these = Reachable {
            from: &commits,
            without: ends,
        };
        let args = ["rev-list", "--ignore-missing", "--stdin"];
        let outside = self.run_with_input(&args, &these.lines()).await?;
        let outside = String::from_utf8_lossy(&outside);
        let outside: HashSet<&str> = outside.lines().collect();
        commits.retain(|commit| !outside.contains(commit.as_str()));
        Ok(commits.into_iter().collect())
    }

    /// When each of the commits was made.
    pub async fn dates(&self, commits: &[String]) -> Result<HashMap<String, String>> {
        let commits = self.existing(commits).await?;
        if commits.is_empty() {
            return Ok(HashMap::new());
        }
        let args = [
            "log",
            "--no-show-signature",
            "--no-walk=unsorted",
            "--format=%H %cI",
            "--stdin",
        ];
        let input = commits.join("\n") + "\n";
        let text = self.run_with_input(&args, input.as_bytes()).await?;
        let lines = String::from_utf8_lossy(&text);
        let pairs = lines.lines().filter_map(|line| line.split_once(' '));
        Ok(pairs
            .map(|(id, date)| (id.to_owned(), date.to_owned()))
            .collect())
    }

    /// What is found in a file as it is in the last commit. `None` if nobody can
    /// tell, for example because it is too large.
    pub async fn screen_now(&self, path: &str) -> Option<Vec<Found>> {
        let git = Git::cut_off(self.path());
        let object = format!("HEAD:{path}");
        let Ok(size) = git.line(&["cat-file", "-s", &object]).await else {
            // Without this file in the last commit, there is nothing in it.
            return self.head().await.map(|_| Vec::new());
        };
        if size.parse::<u64>().ok()? > MOST_BYTES {
            return None;
        }
        let content = git.run(&["cat-file", "blob", &object]).await.ok()?;
        let mut reader = PatchReader::default();
        reader.new_file(path, &content);
        let report = reader.finish();
        (report.more == 0 && report.unread.is_empty()).then_some(report.found)
    }
}
