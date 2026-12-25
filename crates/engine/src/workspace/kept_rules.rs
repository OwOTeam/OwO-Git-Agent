//! What a ruleset said before it was changed or deleted here, word for word.

use std::path::PathBuf;

use owo_git_domain::time::rfc3339;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Workspace;
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::{read_json, write_json};

/// For each project. Older ones go away.
const MOST_KEPT: usize = 30;
const MOST_SHOWN: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kept {
    pub at: i64,
    pub name: String,
    /// The number it had.
    pub set: u64,
    /// It was deleted, and not only changed.
    pub deleted: bool,
    pub text: Value,
}

/// A ruleset that can be made again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeptRules {
    pub key: String,
    pub name: String,
    pub at: String,
}

impl Workspace {
    fn kept_rules_folder(&self, project: &str) -> PathBuf {
        let project = self.project_id(project);
        self.home.data.join("branch-rules").join(project)
    }

    /// Returns the key with which it can be found again.
    pub(super) fn keep_rules(&self, project: &str, set: &Value, deleted: bool) -> Result<String> {
        let folder = self.kept_rules_folder(project);
        std::fs::create_dir_all(&folder)?;
        let set_id = set["id"].as_u64().unwrap_or_default();
        let kept = Kept {
            at: now(),
            name: set["name"].as_str().unwrap_or_default().to_owned(),
            set: set_id,
            deleted,
            text: set.clone(),
        };
        let mut key = format!("{:012}-{set_id}", kept.at);
        // Two changes within one second.
        while folder.join(format!("{key}.json")).exists() {
            key.push('b');
        }
        write_json(&folder.join(format!("{key}.json")), &kept)?;
        let mut all = self.keys_of_rules(project);
        while all.len() > MOST_KEPT {
            let _ = std::fs::remove_file(folder.join(format!("{}.json", all.remove(0))));
        }
        Ok(key)
    }

    pub(super) fn kept(&self, project: &str, key: &str) -> Result<Kept> {
        let gone = || EngineError::new("branch_rules_changed", key);
        // Only names that this program gives lead to a file.
        let plain = |c: char| c.is_ascii_digit() || c == '-' || c == 'b';
        if key.is_empty() || !key.chars().all(plain) {
            return Err(EngineError::new("bad_request", "kept"));
        }
        let file = self.kept_rules_folder(project).join(format!("{key}.json"));
        read_json(&file)?.ok_or_else(gone)
    }

    pub(super) fn forget_rules(&self, project: &str, key: &str) {
        let file = self.kept_rules_folder(project).join(format!("{key}.json"));
        if let Err(error) = std::fs::remove_file(file) {
            tracing::warn!(%error, "a kept ruleset is still there");
        }
    }

    /// Newest first. Those in `there` are still on GitHub: deleting them failed
    /// in a way that nobody could be sure of.
    pub(super) fn removed_rules(&self, project: &str, there: &[u64]) -> Vec<KeptRules> {
        let mut found = Vec::new();
        for key in self.keys_of_rules(project).into_iter().rev() {
            match self.kept(project, &key) {
                Ok(kept) if kept.deleted && !there.contains(&kept.set) => found.push(KeptRules {
                    key,
                    name: kept.name,
                    at: rfc3339(kept.at),
                }),
                Ok(_) => {}
                Err(error) => tracing::warn!(code = error.code, "a kept ruleset cannot be read"),
            }
        }
        found.truncate(MOST_SHOWN);
        found
    }

    /// Oldest first: the names begin with the time.
    fn keys_of_rules(&self, project: &str) -> Vec<String> {
        let files = std::fs::read_dir(self.kept_rules_folder(project));
        let names = files.into_iter().flatten().flatten().filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            name.strip_suffix(".json").map(str::to_owned)
        });
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }
}
