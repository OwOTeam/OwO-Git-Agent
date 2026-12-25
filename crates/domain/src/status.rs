//! Parses `git status --porcelain=v2 --branch --show-stash -z`.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Untracked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileChange {
    pub path: String,
    pub old_path: Option<String>,
    pub kind: ChangeKind,
    /// Set if this is a submodule and not a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub submodule: Option<Inside>,
}

/// What is different in a submodule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Inside {
    /// Another commit is open than the one that is noted.
    pub commit: bool,
    /// Its files have changes. Only the submodule itself can commit them.
    pub changes: bool,
    pub untracked: bool,
}

/// What each side did to a conflicted file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    BothModified,
    BothAdded,
    BothDeleted,
    AddedByUs,
    AddedByThem,
    DeletedByUs,
    DeletedByThem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConflictEntry {
    pub path: String,
    pub kind: ConflictKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Status {
    /// Commit id of HEAD, or `None` before the first commit.
    pub head: Option<String>,
    /// Branch name, or `None` when HEAD is detached.
    pub branch: Option<String>,
    pub upstream: Option<String>,
    /// The upstream is configured but its branch no longer exists.
    pub upstream_gone: bool,
    pub ahead: u32,
    pub behind: u32,
    pub stashes: u32,
    pub staged: Vec<FileChange>,
    pub unstaged: Vec<FileChange>,
    pub conflicts: Vec<ConflictEntry>,
}

impl Status {
    /// Number of distinct files with changes.
    pub fn changed_files(&self) -> usize {
        let mut paths: Vec<&str> = self
            .staged
            .iter()
            .chain(&self.unstaged)
            .map(|change| change.path.as_str())
            .chain(self.conflicts.iter().map(|entry| entry.path.as_str()))
            .collect();
        paths.sort_unstable();
        paths.dedup();
        paths.len()
    }

    /// True when a tracked file differs from HEAD. Untracked files do not
    /// count: they do not stop a merge or rebase from starting.
    pub fn has_tracked_changes(&self) -> bool {
        !self.staged.is_empty()
            || !self.conflicts.is_empty()
            || self
                .unstaged
                .iter()
                .any(|change| change.kind != ChangeKind::Untracked)
    }
}

/// Unknown records are skipped: a newer Git may add some.
pub fn parse_status(output: &[u8]) -> Status {
    let text = String::from_utf8_lossy(output);
    let mut status = Status::default();
    let mut has_counts = false;
    let mut records = text.split('\0');

    while let Some(record) = records.next() {
        let Some((tag, rest)) = record.split_once(' ') else {
            continue;
        };
        match tag {
            "#" => has_counts |= parse_header(rest, &mut status),
            "1" => {
                // XY sub mH mI mW hH hI path
                let fields: Vec<&str> = rest.splitn(8, ' ').collect();
                if let [xy, sub, .., path] = fields[..]
                    && fields.len() == 8
                {
                    push_change(&mut status, xy, sub, path, None);
                }
            }
            "2" => {
                // XY sub mH mI mW hH hI score path, then the old path
                let old_path = records.next().unwrap_or_default();
                let fields: Vec<&str> = rest.splitn(9, ' ').collect();
                if let [xy, sub, .., path] = fields[..]
                    && fields.len() == 9
                {
                    push_change(&mut status, xy, sub, path, Some(old_path));
                }
            }
            "u" => {
                // XY sub m1 m2 m3 mW h1 h2 h3 path
                let fields: Vec<&str> = rest.splitn(10, ' ').collect();
                if let [xy, .., path] = fields[..]
                    && fields.len() == 10
                    && let Some(kind) = conflict_kind(xy)
                {
                    status.conflicts.push(ConflictEntry {
                        path: path.to_owned(),
                        kind,
                    });
                }
            }
            "?" => status.unstaged.push(FileChange {
                path: rest.to_owned(),
                old_path: None,
                kind: ChangeKind::Untracked,
                submodule: None,
            }),
            _ => {}
        }
    }
    status.upstream_gone = status.upstream.is_some() && !has_counts;
    status
}

/// Returns true for the record that carries the ahead and behind counts.
fn parse_header(rest: &str, status: &mut Status) -> bool {
    let Some((name, value)) = rest.split_once(' ') else {
        return false;
    };
    match name {
        "branch.oid" if value != "(initial)" => status.head = Some(value.to_owned()),
        "branch.head" if value != "(detached)" => status.branch = Some(value.to_owned()),
        "branch.upstream" => status.upstream = Some(value.to_owned()),
        "branch.ab" => {
            for part in value.split(' ') {
                if let Some(count) = part.strip_prefix('+') {
                    status.ahead = count.parse().unwrap_or(0);
                } else if let Some(count) = part.strip_prefix('-') {
                    status.behind = count.parse().unwrap_or(0);
                }
            }
            return true;
        }
        "stash" => status.stashes = value.parse().unwrap_or(0),
        _ => {}
    }
    false
}

/// Reads `SCMU`, with a dot for what does not apply. Files have an `N`.
fn inside(sub: &str) -> Option<Inside> {
    let letters = sub.strip_prefix('S')?;
    Some(Inside {
        commit: letters.contains('C'),
        changes: letters.contains('M'),
        untracked: letters.contains('U'),
    })
}

fn push_change(status: &mut Status, xy: &str, sub: &str, path: &str, old_path: Option<&str>) {
    let mut letters = xy.chars();
    let staged = letters.next().and_then(change_kind);
    let unstaged = letters.next().and_then(change_kind);
    let change = |kind: ChangeKind| FileChange {
        path: path.to_owned(),
        old_path: match kind {
            ChangeKind::Renamed | ChangeKind::Copied => old_path.map(str::to_owned),
            _ => None,
        },
        kind,
        submodule: inside(sub),
    };
    if let Some(kind) = staged {
        status.staged.push(change(kind));
    }
    if let Some(kind) = unstaged {
        status.unstaged.push(change(kind));
    }
}

/// Maps the letters shared by `git status` and `git diff --name-status`.
pub fn change_kind(letter: char) -> Option<ChangeKind> {
    match letter {
        'A' => Some(ChangeKind::Added),
        'M' => Some(ChangeKind::Modified),
        'D' => Some(ChangeKind::Deleted),
        'R' => Some(ChangeKind::Renamed),
        'C' => Some(ChangeKind::Copied),
        'T' => Some(ChangeKind::TypeChanged),
        _ => None,
    }
}

fn conflict_kind(xy: &str) -> Option<ConflictKind> {
    match xy {
        "UU" => Some(ConflictKind::BothModified),
        "AA" => Some(ConflictKind::BothAdded),
        "DD" => Some(ConflictKind::BothDeleted),
        "AU" => Some(ConflictKind::AddedByUs),
        "UA" => Some(ConflictKind::AddedByThem),
        "DU" => Some(ConflictKind::DeletedByUs),
        "UD" => Some(ConflictKind::DeletedByThem),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branch_counts_and_every_kind_of_record() {
        let output = b"# branch.oid 1234\0# branch.head main\0# branch.upstream origin/main\0\
            # branch.ab +2 -3\0# stash 1\0\
            1 MM N... 100644 100644 100644 aaa bbb src/a file.rs\0\
            2 R. N... 100644 100644 100644 aaa bbb R100 new.rs\0old.rs\0\
            u UD N... 100644 100644 000000 100644 a b c gone.rs\0\
            ? notes.txt\0";
        let status = parse_status(output);
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!((status.ahead, status.behind, status.stashes), (2, 3, 1));
        assert!(!status.upstream_gone);
        assert_eq!(status.staged.len(), 2);
        assert_eq!(status.staged[0].path, "src/a file.rs");
        assert_eq!(status.staged[1].old_path.as_deref(), Some("old.rs"));
        assert_eq!(status.unstaged.len(), 2);
        assert_eq!(status.conflicts[0].kind, ConflictKind::DeletedByThem);
        assert_eq!(status.changed_files(), 4);
    }

    #[test]
    fn tells_submodules_from_files() {
        let status = parse_status(
            b"1 .M SC.. 160000 160000 160000 aaa aaa lib\0\
            1 .M S.MU 160000 160000 160000 aaa aaa icons\0\
            1 .M N... 100644 100644 100644 aaa aaa file\0",
        );
        let inside: Vec<_> = status.unstaged.iter().map(|one| one.submodule).collect();
        let moved = Inside {
            commit: true,
            ..Inside::default()
        };
        let changed = Inside {
            commit: false,
            changes: true,
            untracked: true,
        };
        assert_eq!(inside, [Some(moved), Some(changed), None]);
    }

    #[test]
    fn new_repository_and_detached_head_have_no_names() {
        let status = parse_status(b"# branch.oid (initial)\0# branch.head (detached)\0");
        assert_eq!((status.head, status.branch), (None, None));
    }

    #[test]
    fn upstream_without_counts_is_gone() {
        let status = parse_status(b"# branch.head a\0# branch.upstream origin/a\0");
        assert!(status.upstream_gone);
    }

    #[test]
    fn untracked_files_do_not_block_a_merge() {
        assert!(!parse_status(b"? a\0").has_tracked_changes());
        assert!(!parse_status(b"garbage\0\0x").has_tracked_changes());
    }
}
