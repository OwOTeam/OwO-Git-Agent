//! The rules for ignored files: where they are, what they leave out and why.
//! This part only reads; `rules` changes them.

use std::path::{Path, PathBuf};

use owo_git_domain::ignore::{Reason, has_rules, parse_ignored, parse_reasons};
use serde::{Deserialize, Serialize};

use super::Git;
use super::run::{Network, failure};
use crate::error::{EngineError, Result};

/// Nobody writes rules of this length by hand.
const MOST_BYTES: u64 = 512 * 1024;

/// For whom the rules of a file apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RulePlace {
    /// Part of the project, for everybody who works on it.
    Project,
    /// Only for this copy of the project: `info/exclude`.
    Copy,
    /// For all projects of the user. It is not changed here.
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleFile {
    pub place: RulePlace,
    /// Inside of the project for `Project`, otherwise the whole path.
    pub path: String,
    /// Empty if there is no such file yet.
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct IgnoreRules {
    pub files: Vec<RuleFile>,
    /// Files that a rule names, but Git keeps because it already knew them.
    pub without_effect: Vec<String>,
    /// There are more of them than fit into the list.
    pub more: bool,
}

#[derive(Debug, Serialize)]
pub struct Ignored {
    /// Folders end with a slash and stand for everything in them.
    pub paths: Vec<String>,
    pub more: bool,
}

impl Git {
    pub async fn ignore_rules(&self, limit: usize) -> Result<IgnoreRules> {
        let mut paths = self.rule_paths().await?;
        paths.sort_by_key(|path| (path.matches('/').count(), path.to_lowercase()));
        let mut files = Vec::new();
        for path in paths {
            // Git does not follow links here either.
            if self.real_folder(&path).await.is_err() {
                continue;
            }
            if let Some(text) = read_rules(&self.path().join(&path)).await? {
                let place = RulePlace::Project;
                files.push(RuleFile { place, path, text });
            }
        }
        let own = [
            (RulePlace::Copy, Some(self.exclude_file().await?)),
            (RulePlace::User, self.user_excludes().await?),
        ];
        for (place, file) in own {
            let Some(file) = file else { continue };
            let text = read_rules(&file).await?.unwrap_or_default();
            let path = file.to_string_lossy().into_owned();
            files.push(RuleFile { place, path, text });
        }
        let args = [
            "ls-files",
            "-z",
            "--cached",
            "--ignored",
            "--exclude-standard",
        ];
        let output = self.run(&args).await?;
        let known = String::from_utf8_lossy(&output);
        let mut known = known.split('\0').filter(|name| !name.is_empty());
        let without_effect = known.by_ref().take(limit).map(str::to_owned).collect();
        Ok(IgnoreRules {
            files,
            without_effect,
            more: known.next().is_some(),
        })
    }

    /// Everything that is ignored. A folder that has nothing else in it is one
    /// entry, so the list stays short.
    pub async fn ignored(&self, limit: usize) -> Result<Ignored> {
        let output = self.run(&IGNORED).await?;
        let mut paths = parse_ignored(&String::from_utf8_lossy(&output));
        let more = paths.len() > limit;
        paths.truncate(limit);
        Ok(Ignored { paths, more })
    }

    /// The same without a limit, and without folders that are empty.
    pub async fn ignored_files(&self) -> Result<Vec<String>> {
        let mut args = IGNORED.to_vec();
        args.push("--no-empty-directory");
        let output = self.run(&args).await?;
        Ok(parse_ignored(&String::from_utf8_lossy(&output)))
    }

    /// What is directly in a folder and ignored.
    pub async fn ignored_in(&self, folder: &str, limit: usize) -> Result<Ignored> {
        let folder = folder.trim_end_matches('/');
        let place = self.inside(folder)?;
        // Asked about something in it, so that the folder is no link either. A
        // dot would not do: it counts as the folder itself.
        self.real_folder(&format!("{folder}/x")).await?;
        let mut all = Vec::new();
        let mut entries = tokio::fs::read_dir(place).await?;
        while let Some(entry) = entries.next_entry().await? {
            let name = entry.file_name();
            // Such a name could not be sent back.
            let Some(name) = name.to_str().filter(|name| *name != ".git") else {
                continue;
            };
            let end = if entry.file_type().await?.is_dir() {
                "/"
            } else {
                ""
            };
            all.push(format!("{folder}/{name}{end}"));
        }
        let output = self.run(&IGNORED).await?;
        let whole = parse_ignored(&String::from_utf8_lossy(&output));
        // A folder without a rule of its own is ignored if all files in it are.
        let covered = |path: &String| {
            let within = |outer: &String| outer.ends_with('/') && path.starts_with(outer.as_str());
            whole.iter().any(|outer| outer == path || within(outer))
        };
        let mut paths: Vec<String> = all.into_iter().filter(covered).collect();
        paths.sort_by_key(|path| (!path.ends_with('/'), path.to_lowercase()));
        let more = paths.len() > limit;
        paths.truncate(limit);
        Ok(Ignored { paths, more })
    }

    /// The rule because of which a path is ignored. None if it is not, or if it
    /// is a folder in which only all the files are.
    pub async fn ignore_reason(&self, path: &str) -> Result<Option<Reason>> {
        self.inside(path.trim_end_matches('/'))?;
        let args = ["check-ignore", "-z", "--verbose", "--stdin"];
        let input = format!("{path}\0");
        let output = self
            .execute(&args, Some(input.as_bytes()), &[], Network::None)
            .await?;
        match output.status.code() {
            // One means that nothing is ignored.
            Some(0 | 1) => {
                let reasons = parse_reasons(&String::from_utf8_lossy(&output.stdout));
                // The last rule can also take a file back in.
                Ok(reasons
                    .into_iter()
                    .find(|reason| !reason.rule.starts_with('!')))
            }
            _ => Err(failure(&output)),
        }
    }

    /// All `.gitignore` files that have an effect, also those that ignore
    /// themselves. Those in a folder that is left out as a whole have none.
    async fn rule_paths(&self) -> Result<Vec<String>> {
        let known = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--deduplicate",
        ];
        let mut paths = Vec::new();
        for args in [&known, &IGNORED] {
            let output = self.run(args).await?;
            let names = String::from_utf8_lossy(&output);
            paths.extend(
                names
                    .split('\0')
                    .filter(|name| has_rules(name))
                    .map(str::to_owned),
            );
        }
        Ok(paths)
    }

    /// The rules for this copy only. In a worktree, they are not below its
    /// folder.
    pub(super) async fn exclude_file(&self) -> Result<PathBuf> {
        let args = ["rev-parse", "--git-path", "info/exclude"];
        Ok(self.path().join(self.line(&args).await?))
    }

    pub(super) async fn user_excludes(&self) -> Result<Option<PathBuf>> {
        if let Some(file) = self.config_path("core.excludesFile").await? {
            return Ok(Some(self.path().join(file)));
        }
        // Where Git looks if nothing is set.
        let folder = match std::env::var_os("XDG_CONFIG_HOME").filter(|folder| !folder.is_empty()) {
            Some(folder) => Some(PathBuf::from(folder)),
            None => directories::BaseDirs::new().map(|user| user.home_dir().join(".config")),
        };
        Ok(folder.map(|folder| folder.join("git/ignore")))
    }
}

const IGNORED: [&str; 6] = [
    "ls-files",
    "-z",
    "--others",
    "--ignored",
    "--exclude-standard",
    "--directory",
];

/// None if there is no such file, or something else in its place.
pub(super) async fn read_rules(file: &Path) -> Result<Option<String>> {
    match tokio::fs::symlink_metadata(file).await {
        Ok(info) if info.is_file() && info.len() > MOST_BYTES => {
            Err(EngineError::code("too_large"))
        }
        Ok(info) if info.is_file() => {
            let bytes = tokio::fs::read(file).await?;
            Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
        }
        _ => Ok(None),
    }
}
