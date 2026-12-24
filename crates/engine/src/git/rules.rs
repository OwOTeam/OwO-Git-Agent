//! Changing the rules for ignored files. First comes a trial in an empty
//! repository elsewhere: Git itself says there what the new rules would do,
//! and the project stays as it is.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use owo_git_domain::ignore::has_rules;
use serde::Serialize;

use super::Git;
use super::ignore::{RulePlace, read_rules};
use super::run::{Network, failure};
use crate::error::{EngineError, Result};

/// What would change if the rules were saved.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct RuleTrial {
    /// Files that would be ignored from then on.
    pub more: Affected,
    /// Files that would show up as new.
    pub less: Affected,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Affected {
    /// The first ones.
    pub paths: Vec<String>,
    pub count: usize,
}

type Names = BTreeSet<Vec<u8>>;

impl Git {
    /// Compares the rules on the disk with `text` in one of the files.
    pub async fn try_rules(
        &self,
        place: RulePlace,
        path: &str,
        text: &str,
        limit: usize,
    ) -> Result<RuleTrial> {
        self.rules_to_change(place, path).await?;
        let all = self.names(&["--cached", "--others"]).await?;
        // Rules do nothing to files that Git knows already.
        let known = self.names(&["--cached"]).await?;
        let mirror = Mirror::new(self, &all).await?;
        let others: Vec<u8> = all
            .difference(&known)
            .flat_map(|name| name.iter().copied().chain([0]))
            .collect();
        let before = mirror.ignored(&others).await?;
        let changed = match place {
            RulePlace::Project => mirror.git.path().join(path),
            _ => mirror.exclude(),
        };
        write(&changed, text.as_bytes()).await?;
        let after = mirror.ignored(&others).await?;
        Ok(RuleTrial {
            more: affected(&after, &before, limit),
            less: affected(&before, &after, limit),
        })
    }

    /// Writes the rules if the file still contains `old`, which is what the
    /// user saw. The same call with both exchanged takes the change back.
    pub async fn save_rules(
        &self,
        place: RulePlace,
        path: &str,
        old: &str,
        new: &str,
    ) -> Result<()> {
        let file = self.rules_to_change(place, path).await?;
        if read_rules(&file).await?.unwrap_or_default() != old {
            return Err(EngineError::new("file_changed", path));
        }
        write(&file, new.as_bytes()).await
    }

    /// Only files with rules can be changed this way, and never those that
    /// apply to all projects of the user.
    async fn rules_to_change(&self, place: RulePlace, path: &str) -> Result<PathBuf> {
        match place {
            RulePlace::Project if has_rules(path) => self.writable(path).await,
            RulePlace::Copy => self.exclude_file().await,
            _ => Err(EngineError::new("bad_path", path)),
        }
    }

    async fn names(&self, kinds: &[&str]) -> Result<Names> {
        let output = self.run(&[&["ls-files", "-z"], kinds].concat()).await?;
        let names = output.split(|byte| *byte == 0);
        Ok(names
            .filter(|name| !name.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    }
}

/// An empty repository with the same rules as the project. It is deleted when
/// it is dropped.
struct Mirror {
    git: Git,
    /// Settings that decide which rules fit.
    settings: Vec<String>,
    _folder: tempfile::TempDir,
}

impl Mirror {
    async fn new(project: &Git, names: &Names) -> Result<Self> {
        let folder = tempfile::Builder::new().prefix("owo-rules-").tempdir()?;
        let git = Git::new(folder.path());
        git.run(&["init", "--quiet", "--template="]).await?;
        let mut settings = Vec::new();
        let case = project.config_flag("core.ignoreCase").await?;
        settings.push(format!("core.ignoreCase={case}"));
        if let Some(file) = project.user_excludes().await? {
            settings.push(format!("core.excludesFile={}", file.to_string_lossy()));
        }
        let mirror = Mirror {
            git,
            settings,
            _folder: folder,
        };
        if let Some(text) = read_rules(&project.exclude_file().await?).await? {
            write(&mirror.exclude(), text.as_bytes()).await?;
        }
        for name in names {
            let Ok(name) = std::str::from_utf8(name) else {
                continue;
            };
            if let Some(folder) = name.strip_suffix('/') {
                // A repository inside of this one. Rules for folders only fit
                // if Git sees a folder there.
                let place = mirror.git.inside(folder)?;
                tokio::fs::create_dir_all(place).await?;
            } else if has_rules(name) && project.real_folder(name).await.is_ok() {
                let place = mirror.git.inside(name)?;
                if let Some(text) = read_rules(&project.path().join(name)).await? {
                    write(&place, text.as_bytes()).await?;
                }
            }
        }
        Ok(mirror)
    }

    fn exclude(&self) -> PathBuf {
        self.git.path().join(".git/info/exclude")
    }

    async fn ignored(&self, names: &[u8]) -> Result<Names> {
        let mut args = Vec::new();
        for setting in &self.settings {
            args.extend(["-c", setting.as_str()]);
        }
        args.extend(["check-ignore", "-z", "--no-index", "--stdin"]);
        let output = self
            .git
            .execute(&args, Some(names), &[], Network::None)
            .await?;
        match output.status.code() {
            // One means that nothing is ignored.
            Some(0 | 1) => {
                let names = output.stdout.split(|byte| *byte == 0);
                Ok(names
                    .filter(|name| !name.is_empty())
                    .map(<[u8]>::to_vec)
                    .collect())
            }
            _ => Err(failure(&output)),
        }
    }
}

/// What is only in the first list.
fn affected(these: &Names, those: &Names, limit: usize) -> Affected {
    let mut names = these.difference(those);
    let paths: Vec<String> = names
        .by_ref()
        .take(limit)
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    let count = paths.len() + names.count();
    Affected { paths, count }
}

async fn write(file: &Path, text: &[u8]) -> Result<()> {
    if let Some(folder) = file.parent() {
        tokio::fs::create_dir_all(folder).await?;
    }
    tokio::fs::write(file, text).await?;
    Ok(())
}
