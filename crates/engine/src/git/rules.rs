//! Changing the rules for ignored files. First comes a trial in an empty
//! repository elsewhere: Git itself says there what the new rules would do,
//! and the project stays as it is.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use owo_git_domain::ignore::{Offer, Scope, has_rules, rules_for, with_rule};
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
    /// Files that the rules would name from then on, without any effect: Git
    /// knows them already.
    pub kept: Affected,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Affected {
    /// The first ones.
    pub paths: Vec<String>,
    pub count: usize,
}

/// A file with rules that could name another file, and how.
#[derive(Debug, Serialize)]
pub struct RuleChoice {
    pub place: RulePlace,
    pub path: String,
    /// What is in it now. Saving asks for it.
    pub text: String,
    pub rules: Vec<NewRule>,
}

#[derive(Debug, Serialize)]
pub struct NewRule {
    pub scope: Scope,
    /// Which folder, for a rule about one. It ends with a slash.
    pub folder: Option<String>,
    pub rule: String,
    /// The whole file with this rule.
    pub text: String,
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
        let list: Vec<u8> = all
            .iter()
            .flat_map(|name| name.iter().copied().chain([0]))
            .collect();
        let before = mirror.ignored(&list).await?;
        let changed = match place {
            RulePlace::Project => mirror.git.path().join(path),
            _ => mirror.exclude(),
        };
        write(&changed, text.as_bytes()).await?;
        let after = mirror.ignored(&list).await?;
        let (named, unnamed) = (&after - &before, &before - &after);
        Ok(RuleTrial {
            more: affected(named.difference(&known), limit),
            less: affected(unnamed.difference(&known), limit),
            kept: affected(named.intersection(&known), limit),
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
        let now = read_rules(&file).await?.unwrap_or_default();
        // Reading replaces what is no text. Written back, it would be lost.
        if now.contains(char::REPLACEMENT_CHARACTER) {
            return Err(EngineError::new("not_text", path));
        }
        // Editors only know one kind of line end. The file keeps its own.
        let plain = |text: &str| text.replace("\r\n", "\n");
        if plain(&now) != plain(old) {
            return Err(EngineError::new("file_changed", path));
        }
        let mut text = plain(new);
        if now.contains("\r\n") {
            text = text.replace('\n', "\r\n");
        }
        self.write_file(file, text.into_bytes()).await
    }

    /// Where and how a new file could be ignored, or a folder if `path` ends
    /// with a slash. Not for what Git knows already: a rule has no effect on it.
    pub async fn rule_choices(&self, path: &str) -> Result<Vec<RuleChoice>> {
        self.inside(path)?;
        let known = self.run(&["ls-files", "-z", "--", path]).await?;
        if !known.is_empty() && !(path.ends_with('/') && self.anything_new_in(path).await?) {
            return Err(EngineError::new("git_already_tracked", path));
        }
        let mut choices = Vec::new();
        let mut folder = "";
        loop {
            let file = if folder.is_empty() {
                ".gitignore".to_owned()
            } else {
                format!("{folder}/.gitignore")
            };
            let there = self.real_folder(&file).await.is_ok();
            let text = read_rules(&self.path().join(&file))
                .await?
                .filter(|_| there);
            // The one at the top can be made, others only if they are in use.
            if folder.is_empty() || text.is_some() {
                let text = text.unwrap_or_default();
                choices.extend(choice(RulePlace::Project, file, text, path, folder));
            }
            let start = if folder.is_empty() {
                0
            } else {
                folder.len() + 1
            };
            let Some(end) = path[start..].find('/') else {
                break;
            };
            folder = &path[..start + end];
        }
        let own = self.exclude_file().await?;
        let text = read_rules(&own).await?.unwrap_or_default();
        let own = own.to_string_lossy().into_owned();
        choices.extend(choice(RulePlace::Copy, own, text, path, ""));
        Ok(choices)
    }

    async fn anything_new_in(&self, folder: &str) -> Result<bool> {
        let args = [
            "ls-files",
            "-z",
            "--others",
            "--exclude-standard",
            "--directory",
            "--no-empty-directory",
            "--",
            folder,
        ];
        Ok(!self.run(&args).await?.is_empty())
    }

    /// Lets Git forget files that are ignored anyway. They stay on the disk.
    /// With `dry`, it only says which ones that would be.
    pub async fn stop_tracking(&self, paths: &[String], dry: bool) -> Result<Vec<String>> {
        for path in paths {
            self.inside(path)?;
        }
        let listed = |first: &[&str]| -> Vec<String> {
            let words = first.iter().map(|word| (*word).to_owned());
            words.chain(paths.iter().cloned()).collect()
        };
        let list = listed(&[
            "ls-files",
            "-z",
            "--cached",
            "--ignored",
            "--exclude-standard",
            "--",
        ]);
        let list: Vec<&str> = list.iter().map(String::as_str).collect();
        let output = self.run(&list).await?;
        let found: BTreeSet<String> = String::from_utf8_lossy(&output)
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        // Anything else would show up as new and could be committed again.
        let wanted: BTreeSet<String> = paths.iter().cloned().collect();
        if paths.is_empty() || found != wanted {
            return Err(EngineError::code("git_outdated_view"));
        }
        let mut args = vec!["rm", "--cached", "--quiet"];
        if dry {
            args.push("--dry-run");
        }
        let args = listed(&[&args[..], &["--"]].concat());
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.run(&args).await?;
        Ok(found.into_iter().collect())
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

/// None if a file with rules in `folder` cannot say anything about the path.
fn choice(
    place: RulePlace,
    file: String,
    text: String,
    path: &str,
    folder: &str,
) -> Option<RuleChoice> {
    let new = |offer: Offer| NewRule {
        text: with_rule(&text, &offer.rule),
        scope: offer.scope,
        folder: offer.folder,
        rule: offer.rule,
    };
    let rules: Vec<_> = rules_for(path, folder).into_iter().map(new).collect();
    (!rules.is_empty()).then_some(RuleChoice {
        place,
        path: file,
        text,
        rules,
    })
}

fn affected<'a>(mut names: impl Iterator<Item = &'a Vec<u8>>, limit: usize) -> Affected {
    let paths: Vec<String> = names
        .by_ref()
        .take(limit)
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    let count = paths.len() + names.count();
    Affected { paths, count }
}

/// Only for the copy, in which nothing can be lost.
async fn write(file: &Path, text: &[u8]) -> Result<()> {
    if let Some(folder) = file.parent() {
        tokio::fs::create_dir_all(folder).await?;
    }
    tokio::fs::write(file, text).await?;
    Ok(())
}
