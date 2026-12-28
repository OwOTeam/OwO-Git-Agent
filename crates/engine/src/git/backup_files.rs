//! Summaries for the backup list. Commands that merely create or expire a
//! backup never calculate line counts.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{Backup, Git};
use crate::error::Result;

/// The list displays at most this many backups.
const SHOWN: usize = 20;

#[derive(Serialize)]
pub struct BackupView {
    #[serde(flatten)]
    pub backup: Backup,
    pub branch_exists: bool,
    /// None for older rows or if Git could not read the snapshot.
    pub files: Option<Vec<SavedFile>>,
}

#[derive(Clone, Serialize)]
pub struct SavedFile {
    pub path: String,
    /// The third parent of a stash holds files that were not tracked.
    pub commit: String,
    pub added: Option<u64>,
    pub removed: Option<u64>,
}

#[derive(Default)]
struct Contents {
    files: Vec<SavedFile>,
    third: Option<String>,
}

impl Git {
    pub async fn backup_list(&self) -> Result<Vec<BackupView>> {
        let backups = self.backups().await?;
        if backups.is_empty() {
            return Ok(Vec::new());
        }
        let branches = self.branch_names().await?;
        let visible = backups.iter().take(SHOWN);
        let commits = visible.clone().map(|one| one.commit.as_str()).collect();
        let saved = self.saved_files(commits).await.unwrap_or_default();
        let untracked = visible
            .filter(|one| one.action == "stash")
            .filter_map(|one| saved.get(&one.commit)?.third.as_deref())
            .collect();
        let others = self.saved_files(untracked).await.unwrap_or_default();
        Ok(backups
            .into_iter()
            .map(|backup| {
                let files = saved.get(&backup.commit).and_then(|entry| {
                    let mut files = entry.files.clone();
                    if backup.action == "stash"
                        && let Some(id) = &entry.third
                    {
                        files.extend_from_slice(&others.get(id)?.files);
                    }
                    Some(files)
                });
                BackupView {
                    branch_exists: branches.contains(&backup.branch),
                    backup,
                    files,
                }
            })
            .collect())
    }

    /// Just as for commit_diff, compare with the first parent. Without rename
    /// detection each path can be opened on its own, including a removed one.
    async fn saved_files(&self, commits: Vec<&str>) -> Result<BTreeMap<String, Contents>> {
        let mut saved = BTreeMap::new();
        if commits.is_empty() {
            return Ok(saved);
        }
        let mut args = vec![
            "show",
            "--no-walk",
            "--root",
            "--diff-merges=first-parent",
            "--no-renames",
            "--numstat",
            "-z",
            "--format=@%H %P",
        ];
        args.extend(commits);
        args.push("--");
        let output = self.run(&args).await?;
        let mut current = None;
        for row in String::from_utf8_lossy(&output).split('\0') {
            if let Some(header) = row.strip_prefix('@') {
                let mut words = header.split_whitespace();
                let Some(id) = words.next() else { continue };
                current = Some(id.to_owned());
                saved.insert(
                    id.to_owned(),
                    Contents {
                        third: words.nth(2).map(str::to_owned),
                        files: Vec::new(),
                    },
                );
            } else if let Some(id) = &current
                && let Some(entry) = saved.get_mut(id)
            {
                let mut fields = row.trim_start_matches('\n').splitn(3, '\t');
                let added = fields.next().and_then(|n| n.parse().ok());
                let removed = fields.next().and_then(|n| n.parse().ok());
                if let Some(path) = fields.next() {
                    entry.files.push(SavedFile {
                        path: path.to_owned(),
                        commit: id.clone(),
                        added,
                        removed,
                    });
                }
            }
        }
        Ok(saved)
    }
}
