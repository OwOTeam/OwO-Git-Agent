//! Explains conflicts and writes their resolution.

use std::collections::BTreeMap;

use owo_git_domain::conflict::{
    ConflictError, Segment, assemble, attach_bases, has_markers, parse_conflicts,
};
use owo_git_domain::diff::{fingerprint, is_binary};
use owo_git_domain::history::Commit;
use owo_git_domain::labels::LabelKind;
use owo_git_domain::status::{ConflictEntry, ConflictKind};
use serde::{Deserialize, Serialize};

use super::Git;
use super::inspect::{CommitRef, Operation, OperationKind};
use super::run::Network;
use super::submodule_conflict::SubmoduleSides;
use crate::error::{EngineError, Result};

const MAX_FILE_BYTES: u64 = 4_000_000;

/// What a side of the conflict is. Git calls them "ours" and "theirs", and
/// swaps the meaning during a rebase. The interface never shows those words
/// alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SideRole {
    /// The branch the user is on.
    CurrentBranch,
    /// The branch being merged in.
    IncomingBranch,
    /// The branch the commits are moved onto, with those already moved.
    RebaseTarget,
    /// The user's own commit that is being moved.
    MovedCommit,
    PickedCommit,
    /// The state before the commit that is being undone.
    BeforeReverted,
    StashedChanges,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Side {
    pub role: SideRole,
    /// Branch name, if a branch points there.
    pub name: Option<String>,
    pub commit: Option<CommitRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConflictOverview {
    pub operation: Option<Operation>,
    pub ours: Side,
    pub theirs: Side,
    pub files: Vec<ConflictEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConflictFile {
    pub path: String,
    pub kind: ConflictKind,
    /// The content cannot be shown line by line; only a whole side can be
    /// chosen. Also set for symbolic links and very large files.
    pub opaque: bool,
    pub segments: Vec<Segment>,
    /// Only for a submodule. It is one of the opaque ones.
    pub submodule: Option<SubmoduleSides>,
    /// Identifies the content `segments` was read from.
    pub version: String,
}

/// The file as decided by the user.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Resolution {
    /// Text for each conflict, by its index.
    pub texts: BTreeMap<usize, String>,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WholeFile {
    Ours,
    Theirs,
    Delete,
    /// The file was already edited elsewhere: take it as it is.
    AsIs,
}

impl Git {
    pub async fn conflicts(&self) -> Result<ConflictOverview> {
        let operation = self.operation().await?;
        let (ours, theirs) = self.sides(operation.as_ref()).await?;
        Ok(ConflictOverview {
            operation,
            ours,
            theirs,
            files: self.status().await?.conflicts,
        })
    }

    async fn sides(&self, operation: Option<&Operation>) -> Result<(Side, Side)> {
        let head = |role| self.side(role, "HEAD");
        Ok(match operation.map(|operation| operation.kind) {
            Some(OperationKind::Merge) => (
                head(SideRole::CurrentBranch).await,
                self.side(SideRole::IncomingBranch, "MERGE_HEAD").await,
            ),
            Some(OperationKind::Rebase) => {
                let folder = self.git_dir().await?.join("rebase-merge");
                let onto = std::fs::read_to_string(folder.join("onto")).unwrap_or_default();
                (
                    self.side(SideRole::RebaseTarget, onto.trim()).await,
                    self.side(SideRole::MovedCommit, "REBASE_HEAD").await,
                )
            }
            Some(OperationKind::CherryPick) => (
                head(SideRole::CurrentBranch).await,
                self.side(SideRole::PickedCommit, "CHERRY_PICK_HEAD").await,
            ),
            Some(OperationKind::Revert) => (
                head(SideRole::CurrentBranch).await,
                self.side(SideRole::BeforeReverted, "REVERT_HEAD").await,
            ),
            None => (
                head(SideRole::CurrentBranch).await,
                Side {
                    role: SideRole::StashedChanges,
                    name: None,
                    commit: None,
                },
            ),
        })
    }

    /// Missing details are left out: they only make the description nicer.
    async fn side(&self, role: SideRole, revision: &str) -> Side {
        let commit = self.commit_ref(revision).await.ok();
        let name = match &commit {
            Some(commit) => self.branch_at(&commit.id).await,
            None => None,
        };
        Side { role, name, commit }
    }

    async fn branch_at(&self, commit: &str) -> Option<String> {
        if let Some(branch) = self.status().await.ok()?.branch
            && self.head().await.as_deref() == Some(commit)
        {
            return Some(branch);
        }
        let mut labels = self.labels(commit).await.ok()?.into_iter();
        let branch = labels.find(|label| label.kind != LabelKind::Tag);
        branch.map(|label| label.name)
    }

    pub async fn conflict_file(&self, path: &str) -> Result<ConflictFile> {
        let entry = self.conflict_entry(path).await?;
        let opaque = ConflictFile {
            path: path.to_owned(),
            kind: entry.kind,
            opaque: true,
            segments: Vec::new(),
            submodule: None,
            version: String::new(),
        };
        if let Some(sides) = self.submodule_sides(path).await? {
            return Ok(ConflictFile {
                version: sides.version(),
                submodule: Some(sides),
                ..opaque
            });
        }
        // Without both sides there are no markers in the file.
        let both_sides = matches!(
            entry.kind,
            ConflictKind::BothModified | ConflictKind::BothAdded
        );
        if !both_sides {
            return Ok(opaque);
        }
        let Some(text) = self.conflict_text(path).await? else {
            return Ok(opaque);
        };
        let mut segments = read_markers(&text)?;
        if let Some(rendered) = self.render_with_base(path).await? {
            attach_bases(&mut segments, &rendered);
        }
        Ok(ConflictFile {
            opaque: false,
            segments,
            version: fingerprint(text.as_bytes()),
            ..opaque
        })
    }

    async fn conflict_entry(&self, path: &str) -> Result<ConflictEntry> {
        let conflicts = self.status().await?.conflicts;
        conflicts
            .into_iter()
            .find(|entry| entry.path == path)
            .ok_or_else(|| EngineError::new("not_conflicted", path))
    }

    /// Text of the file in the working folder, or `None` if it is not text.
    async fn conflict_text(&self, path: &str) -> Result<Option<String>> {
        let file = self.inside(path)?;
        let info = tokio::fs::symlink_metadata(&file).await?;
        if !info.is_file() || info.len() > MAX_FILE_BYTES {
            return Ok(None);
        }
        let content = tokio::fs::read(&file).await?;
        if is_binary(&content) {
            return Ok(None);
        }
        Ok(String::from_utf8(content).ok())
    }

    /// Renders the same conflict with the common ancestor included.
    async fn render_with_base(&self, path: &str) -> Result<Option<Vec<Segment>>> {
        let stages = self
            .run(&["ls-files", "--unmerged", "-z", "--", path])
            .await?;
        let stages = String::from_utf8_lossy(&stages).into_owned();
        // Each record is "mode id stage<TAB>path".
        let id = |stage: &str| {
            stages.split('\0').find_map(|record| {
                let mut fields = record.split('\t').next()?.split(' ').skip(1);
                let id = fields.next()?;
                (fields.next() == Some(stage)).then(|| id.to_owned())
            })
        };
        let (Some(base), Some(ours), Some(theirs)) = (id("1"), id("2"), id("3")) else {
            return Ok(None);
        };
        // The exit code is the number of conflicts, so it is not checked.
        let args = [
            "merge-file",
            "-p",
            "--object-id",
            "--zdiff3",
            &ours,
            &base,
            &theirs,
        ];
        let output = self.execute(&args, None, &[], Network::None).await?;
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(parse_conflicts(&text).ok())
    }

    /// Writes the file and marks it as resolved.
    pub async fn resolve_file(&self, path: &str, resolution: &Resolution) -> Result<()> {
        self.conflict_entry(path).await?;
        let file = self.writable(path).await?;
        let text = self
            .conflict_text(path)
            .await?
            .ok_or_else(|| EngineError::new("not_text", path))?;
        if fingerprint(text.as_bytes()) != resolution.version {
            return Err(EngineError::code("file_changed"));
        }
        let merged = assemble(&read_markers(&text)?, &resolution.texts).map_err(|error| {
            let number = match error {
                ConflictError::Unresolved { index } => index + 1,
                ConflictError::Malformed { line } => line,
            };
            EngineError::new("conflicts_left", number.to_string())
        })?;
        if has_markers(&merged) {
            return Err(EngineError::new("markers_left", path));
        }
        self.write_file(file, merged.into_bytes()).await?;
        self.run(&["add", "--", path]).await?;
        Ok(())
    }

    /// Takes one side for the whole file, deletes it, or accepts it as it is.
    /// `version` is what the user saw, if it is text or a submodule.
    pub async fn resolve_whole(
        &self,
        path: &str,
        choice: WholeFile,
        version: Option<&str>,
    ) -> Result<()> {
        let entry = self.conflict_entry(path).await?;
        if let Some(sides) = self.submodule_sides(path).await? {
            if version.is_some_and(|version| version != sides.version()) {
                return Err(EngineError::code("file_changed"));
            }
            return self.settle_submodule(path, choice, &sides).await;
        }
        if let Some(version) = version.filter(|version| !version.is_empty()) {
            let text = self.conflict_text(path).await?.unwrap_or_default();
            if fingerprint(text.as_bytes()) != version {
                return Err(EngineError::code("file_changed"));
            }
        }
        let missing = match choice {
            WholeFile::Ours => matches!(
                entry.kind,
                ConflictKind::DeletedByUs | ConflictKind::AddedByThem | ConflictKind::BothDeleted
            ),
            WholeFile::Theirs => matches!(
                entry.kind,
                ConflictKind::DeletedByThem | ConflictKind::AddedByUs | ConflictKind::BothDeleted
            ),
            WholeFile::Delete => true,
            WholeFile::AsIs => false,
        };
        if missing {
            self.run(&["rm", "--quiet", "--force", "--", path]).await?;
            return Ok(());
        }
        match choice {
            WholeFile::Ours => {
                self.run(&["checkout", "--ours", "--", path]).await?;
            }
            WholeFile::Theirs => {
                self.run(&["checkout", "--theirs", "--", path]).await?;
            }
            WholeFile::AsIs => {
                if let Some(text) = self.conflict_text(path).await?
                    && has_markers(&text)
                {
                    return Err(EngineError::new("markers_left", path));
                }
            }
            WholeFile::Delete => {}
        }
        self.run(&["add", "--", path]).await?;
        Ok(())
    }

    /// Brings the conflict of a resolved file back, for a second try.
    pub async fn reopen_conflict(&self, path: &str) -> Result<()> {
        self.inside(path)?;
        if self.reopen_submodule(path).await? {
            return Ok(());
        }
        self.run(&["checkout", "--merge", "--", path]).await?;
        Ok(())
    }

    /// Commits of each side that touched the file, newest first.
    pub async fn conflict_commits(&self, path: &str) -> Result<(Vec<Commit>, Vec<Commit>)> {
        let overview = self.conflicts().await?;
        let (Some(ours), Some(theirs)) = (overview.ours.commit, overview.theirs.commit) else {
            return Ok((Vec::new(), Vec::new()));
        };
        const LIMIT: u32 = 10;
        let ours_range = format!("{}..{}", theirs.id, ours.id);
        let theirs_range = match overview.theirs.role {
            SideRole::IncomingBranch => format!("{}..{}", ours.id, theirs.id),
            // The other operations apply exactly one commit.
            _ => format!("{0}^!", theirs.id),
        };
        Ok((
            self.range(&ours_range, path, LIMIT).await?,
            self.range(&theirs_range, path, LIMIT).await?,
        ))
    }
}

fn read_markers(text: &str) -> Result<Vec<Segment>> {
    parse_conflicts(text).map_err(|error| {
        let line = match error {
            ConflictError::Malformed { line } => line,
            ConflictError::Unresolved { index } => index,
        };
        EngineError::new("markers_broken", line.to_string())
    })
}
