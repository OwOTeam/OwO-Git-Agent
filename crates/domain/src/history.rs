//! Parses commits, branches and stashes.

use serde::Serialize;

use crate::time::rfc3339_from_git;

/// Fields end with 0x1f and records with NUL (`git log -z`).
pub const LOG_FORMAT: &str = "--pretty=format:%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%D%x1f%s";

/// One line per branch. Subjects cannot contain a line break.
pub const BRANCH_FORMAT: &str = "--format=%(refname)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(committerdate:unix)%1f%(HEAD)%1f%(symref)%1f%(subject)";

pub const STASH_FORMAT: &str = "--pretty=format:%gd%x1f%at%x1f%gs";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// UTC, like every time in this program.
    pub date: String,
    /// Branches and tags on this commit, as Git prints them.
    pub refs: Vec<String>,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Branch {
    /// `main` or `origin/main`.
    pub name: String,
    pub remote: bool,
    pub current: bool,
    pub head: String,
    pub upstream: Option<String>,
    pub upstream_gone: bool,
    pub ahead: u32,
    pub behind: u32,
    pub date: String,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stash {
    pub index: u32,
    pub date: String,
    pub message: String,
}

pub fn parse_log(output: &[u8]) -> Vec<Commit> {
    String::from_utf8_lossy(output)
        .split('\0')
        .filter_map(|record| {
            let fields: Vec<&str> = record.splitn(7, '\x1f').collect();
            let [id, parents, author, email, date, refs, subject] = fields[..] else {
                return None;
            };
            Some(Commit {
                id: id.to_owned(),
                parents: words(parents, ' '),
                author: author.to_owned(),
                email: email.to_owned(),
                date: rfc3339_from_git(date),
                refs: words(refs, ','),
                subject: subject.to_owned(),
            })
        })
        .collect()
}

pub fn parse_branches(output: &[u8]) -> Vec<Branch> {
    String::from_utf8_lossy(output)
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.splitn(8, '\x1f').collect();
            let [
                refname,
                head,
                upstream,
                track,
                date,
                marker,
                symref,
                subject,
            ] = fields[..]
            else {
                return None;
            };
            // `origin/HEAD` only points at another branch in the list.
            if !symref.is_empty() {
                return None;
            }
            let (name, remote) = match refname.strip_prefix("refs/heads/") {
                Some(name) => (name, false),
                None => (refname.strip_prefix("refs/remotes/")?, true),
            };
            Some(Branch {
                name: name.to_owned(),
                remote,
                current: marker == "*",
                head: head.to_owned(),
                upstream: (!upstream.is_empty()).then(|| upstream.to_owned()),
                upstream_gone: track == "gone",
                ahead: track_count(track, "ahead "),
                behind: track_count(track, "behind "),
                date: rfc3339_from_git(date),
                subject: subject.to_owned(),
            })
        })
        .collect()
}

pub fn parse_stashes(output: &[u8]) -> Vec<Stash> {
    String::from_utf8_lossy(output)
        .split('\0')
        .filter_map(|record| {
            let fields: Vec<&str> = record.splitn(3, '\x1f').collect();
            let [name, date, message] = fields[..] else {
                return None;
            };
            let index = name.strip_prefix("stash@{")?.strip_suffix('}')?;
            Some(Stash {
                index: index.parse().ok()?,
                date: rfc3339_from_git(date),
                message: message.to_owned(),
            })
        })
        .collect()
}

/// Reads `ahead 2, behind 1`.
fn track_count(track: &str, word: &str) -> u32 {
    track
        .split(", ")
        .find_map(|part| part.strip_prefix(word))
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0)
}

fn words(text: &str, separator: char) -> Vec<String> {
    text.split(separator)
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_merge_commit_and_a_root_commit() {
        let output = "a\x1fb c\x1fAnn\x1fa@x\x1f1798104600\x1fHEAD -> main, tag: v1\x1fMerge: x\0\
                      b\x1f\x1fBob\x1fb@x\x1f1798018200\x1f\x1froot";
        let commits = parse_log(output.as_bytes());
        assert_eq!(commits[0].parents, ["b", "c"]);
        assert_eq!(commits[0].refs, ["HEAD -> main", "tag: v1"]);
        assert_eq!(commits[0].date, "2026-12-24T09:30:00Z");
        assert!(commits[1].parents.is_empty() && commits[1].refs.is_empty());
        assert!(parse_log(b"").is_empty());
    }

    #[test]
    fn reads_branches_and_skips_the_remote_head_alias() {
        let output = "refs/heads/feat/x\x1fa\x1forigin/feat/x\x1fahead 2, behind 1\x1fd\x1f*\x1f\x1fone\n\
                      refs/heads/old\x1fb\x1forigin/old\x1fgone\x1fd\x1f \x1f\x1ftwo\n\
                      refs/remotes/origin/HEAD\x1fc\x1f\x1f\x1fd\x1f \x1frefs/remotes/origin/main\x1f\n\
                      refs/remotes/origin/main\x1fc\x1f\x1f\x1fd\x1f \x1f\x1fthree\n";
        let branches = parse_branches(output.as_bytes());
        assert_eq!(branches.len(), 3);
        assert_eq!((branches[0].ahead, branches[0].behind), (2, 1));
        assert!(branches[0].current && branches[0].name == "feat/x");
        assert!(branches[1].upstream_gone);
        assert!(branches[2].remote && branches[2].name == "origin/main");
    }

    #[test]
    fn reads_stashes() {
        let stashes = parse_stashes("stash@{0}\x1fd\x1fOn main: wip".as_bytes());
        assert_eq!(
            (stashes[0].index, stashes[0].message.as_str()),
            (0, "On main: wip")
        );
    }
}
