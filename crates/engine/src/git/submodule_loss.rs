//! What of the submodules is lost for good with a further folder. Their history
//! is kept with that folder, and not with the project.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use owo_git_domain::submodule::Loss;

use super::Git;
use super::inner::own_storage;
use super::rehearse::stamp;
use crate::error::{EngineError, Result};

/// Where work can be that has never been pushed. `*`, `?` or `[` make it a
/// pattern, which may lead to nothing.
const OWN_WORK: [&str; 2] = ["--branches", "--glob=refs/stas[h]"];
const BACKUPS: &str = "refs/owo-backup";
/// Names of ignored files that are given for each submodule.
const MOST_NAMES: usize = 20;

impl Git {
    /// Commits of this repository that no server has, as far as is known here,
    /// without those that are known to come from one.
    async fn own_commits(&self, known: &[&str]) -> Result<u32> {
        let mut wanted = OWN_WORK.to_vec();
        if self.head().await.is_some() {
            wanted.push("HEAD");
        }
        // What is not on this computer does not count.
        let mut args = vec!["rev-list", "--count", "--ignore-missing"];
        args.extend(wanted);
        args.extend(["--not", "--remotes"]);
        args.extend(known);
        let count = self.line(&args).await?;
        count
            .parse()
            .map_err(|_| EngineError::new("git_failed", count))
    }

    /// Backups that hold something no server has. Whoever does not look for
    /// them would not know that they exist.
    async fn own_backups(&self, known: &[&str]) -> Result<usize> {
        let tips = self
            .line(&["for-each-ref", "--format=%(objectname)", BACKUPS])
            .await?;
        if tips.is_empty() {
            return Ok(0);
        }
        let all = format!("--glob={BACKUPS}");
        let mut args = vec!["rev-list", "--ignore-missing", &all, "--not", "--remotes"];
        args.extend(known);
        let only_here = self.line(&args).await?;
        let only_here: HashSet<&str> = only_here.lines().collect();
        Ok(tips.lines().filter(|tip| only_here.contains(tip)).count())
    }

    /// What of the submodules is lost together with this further folder.
    /// `before` is a state of the project whose submodules came from a server.
    pub async fn submodule_losses(&self, before: Option<&str>) -> Result<Vec<Loss>> {
        let root = self.path().canonicalize()?;
        let place = self.git_dir().await?.join("modules");
        let mut losses = Vec::new();
        for name in inside(&place).await? {
            let storage = place.join(&name).canonicalize()?;
            let folder = folder_of(&storage).await;
            let below = folder.as_deref().and_then(|it| it.strip_prefix(&root).ok());
            let path = below.map_or(name, |below| {
                let names = below.iter().map(|name| name.to_string_lossy());
                names.collect::<Vec<_>>().join("/")
            });
            let known = match before {
                Some(before) => {
                    let noted = format!("{before}:{path}");
                    let args = ["rev-parse", "--verify", "--quiet", &noted];
                    self.line(&args).await.ok()
                }
                None => None,
            };
            let loss = loss_of(&storage, folder.as_deref(), path, known.as_deref()).await?;
            losses.extend(loss);
        }
        Ok(losses)
    }
}

async fn inside(place: &Path) -> Result<Vec<String>> {
    let place = place.to_owned();
    let found = tokio::task::spawn_blocking(move || repositories_in(&place)).await;
    found.map_err(|error| EngineError::new("io_failed", error.to_string()))
}

/// `None` if all of it can be downloaded again.
async fn loss_of(
    storage: &Path,
    folder: Option<&Path>,
    path: String,
    known: Option<&str>,
) -> Result<Option<Loss>> {
    let own = Git::of_history(storage);
    let known: Vec<&str> = known.into_iter().collect();
    let commits = own.own_commits(&known).await?;
    let backups = own.own_backups(&known).await?;
    let mut refs = vec!["for-each-ref", "--format=%(objectname) %(refname)"];
    refs.extend(["refs/heads", "refs/stash", BACKUPS]);
    let mut seen = vec![
        own.run(&refs).await?,
        own.head().await.unwrap_or_default().into_bytes(),
    ];
    let (mut files, mut ignored, mut more_ignored) = (0, Vec::new(), false);
    if let Some(folder) = folder {
        let there = Git::new(folder);
        let status = there.status().await?;
        files = status.changed_files();
        seen.push(format!("{status:?}").into_bytes());
        let found = there.ignored(MOST_NAMES).await?;
        (ignored, more_ignored) = (found.paths, found.more);
        seen.push(ignored.join("\0").into_bytes());
    }
    if commits == 0 && files == 0 && backups == 0 && ignored.is_empty() {
        return Ok(None);
    }
    Ok(Some(Loss {
        path,
        commits,
        files,
        backups,
        ignored,
        more_ignored,
        state: stamp(&seen),
    }))
}

/// The folder that belongs to the history of a submodule, if it is there.
async fn folder_of(storage: &Path) -> Option<PathBuf> {
    let storage = storage.canonicalize().ok()?;
    let own = Git::of_history(&storage);
    let folder = own.config("core.worktree").await.ok()??;
    let folder = storage.join(folder).canonicalize().ok()?;
    let back = own_storage(&folder)?.canonicalize().ok()?;
    (back == storage).then_some(folder)
}

/// Names of the repositories below a folder, with slashes.
fn repositories_in(place: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut waiting = vec![String::new()];
    while let Some(name) = waiting.pop() {
        let folder = place.join(&name);
        if !name.is_empty() && folder.join("HEAD").is_file() {
            // It can have submodules of its own.
            waiting.push(format!("{name}/modules"));
            found.push(name);
            continue;
        }
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                let below = entry.file_name().to_string_lossy().into_owned();
                let below = if name.is_empty() {
                    below
                } else {
                    format!("{name}/{below}")
                };
                waiting.push(below);
            }
        }
    }
    found.sort();
    found
}
