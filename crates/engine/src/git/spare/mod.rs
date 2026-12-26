//! Files that only the user has. Git ignores them, so they are in no commit, no
//! backup and no preview, and nearly every command that writes files replaces
//! them without a word. Git has an option against that, but only for two of
//! them. So the operations of this program ask here before they begin, and the
//! commands of agents are looked at after they ran in a copy.

mod operations;

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use owo_git_domain::ignore::is_generated;

use super::integrate::Scratch;
use super::rehearse::stamp;
use super::run::{Network, success};
use super::{Git, Ignored};
use crate::error::{EngineError, Result};

pub(super) const REPLACES: &str = "git_would_replace_ignored";
pub(super) const DELETES: &str = "git_would_delete_ignored";
pub(super) const LOSES: &str = "git_would_lose_work";
/// Names in the message. More would not be read.
const SHOWN: usize = 5;

/// What an operation writes into the folder.
pub(super) enum Writes<'a> {
    /// Every file of a commit that is not in the index, as `reset --hard` does.
    All(&'a str),
    /// What is different in the second one, as when switching.
    Between(&'a str, &'a str),
    /// The same with a tree that was only made for looking.
    Merged(&'a str, &'a Scratch, &'a str),
    /// What each commit has changed, as when it is picked or moved.
    Commits(&'a [String]),
    /// How it was before each commit, as when it is reverted.
    Backwards(&'a [String]),
}

/// A file that is written, and its content as Git names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Written {
    path: String,
    id: String,
    /// The folder of a submodule. Git leaves alone what is in it already.
    submodule: bool,
}

/// What is at a place in the folder.
enum There {
    /// Nothing that would be lost. What a link leads to stays where it is.
    Free,
    File,
    Folder,
    /// A file where a folder is needed.
    Above(String),
}

impl Git {
    /// Where the files are that only the user has. A copy has none, so it looks
    /// into the folder that it stands for.
    fn home(&self) -> &Path {
        self.stands_for.as_deref().unwrap_or(&self.path)
    }

    /// What Git ignores here and nobody can make again, as far as names tell. A
    /// folder that has nothing else in it is one entry, with a slash.
    pub async fn only_here(&self) -> Result<Vec<String>> {
        let home = self.home();
        let mut paths = Git::new(home).ignored_files().await?;
        paths.retain(|path| match path.strip_suffix('/') {
            Some(folder) => holds_files(&home.join(folder)),
            None => !home.join(path).is_symlink(),
        });
        Ok(paths)
    }

    /// The first names of `only_here` for a question, and what stands for all of
    /// them: with a new one, it is another question.
    pub async fn only_here_shown(&self, limit: usize) -> Result<(Ignored, String)> {
        let mut paths = self.only_here().await?;
        let state = stamp(&[paths.join("\0").into_bytes()]);
        let more = paths.len() > limit;
        paths.truncate(limit);
        Ok((Ignored { paths, more }, state))
    }

    /// Refuses an operation that would replace something which is only here.
    /// Call it before anything is changed, also before a backup.
    pub(super) async fn spare(&self, writes: &[Writes<'_>]) -> Result<()> {
        // Most projects have none, and then nothing more has to be read.
        let mine = self.only_here().await?;
        if mine.is_empty() && !self.has_work_apart().await? {
            return Ok(());
        }
        let mut all = HashSet::new();
        for one in writes {
            all.extend(self.written(one).await?);
        }
        self.refuse_writing(&mine, all).await
    }

    pub(super) async fn written(&self, writes: &Writes<'_>) -> Result<Vec<Written>> {
        let changes = ["diff-tree", "-r", "--raw", "-z", "--no-renames"];
        let output = match writes {
            Writes::All(commit) => {
                let mut args = vec!["diff-index", "--cached", "--raw", "-z", "--no-renames"];
                // Also a file that takes the place of a submodule.
                args.extend(["--diff-filter=DT", commit]);
                return Ok(read_raw(&self.run(&args).await?, false));
            }
            Writes::Between(from, to) => {
                let args = [&changes[..], &["--diff-filter=d", from, to]].concat();
                self.run(&args).await?
            }
            Writes::Merged(from, scratch, tree) => {
                let args = [&changes[..], &["--diff-filter=d", from, tree]].concat();
                let env = scratch.env();
                success(self.execute(&args, None, &env, Network::None).await?)?
            }
            Writes::Commits([]) | Writes::Backwards([]) => return Ok(Vec::new()),
            Writes::Commits(ids) | Writes::Backwards(ids) => {
                let each = ["--stdin", "--root", "--no-commit-id"];
                let mut args = [&changes[..], &each].concat();
                args.extend(["--diff-merges=first-parent", "--diff-filter=d"]);
                if matches!(writes, Writes::Backwards(_)) {
                    args.push("-R");
                }
                let list = ids.join("\n") + "\n";
                self.run_with_input(&args, list.as_bytes()).await?
            }
        };
        Ok(read_raw(&output, true))
    }

    /// Files as they are now in the folder of this repository.
    pub(super) async fn as_written(&self, paths: Vec<String>) -> Result<Vec<Written>> {
        let ids = self.content_ids(&paths).await?;
        let pairs = paths.into_iter().zip(ids);
        Ok(pairs
            .map(|(path, id)| Written {
                path,
                id,
                submodule: false,
            })
            .collect())
    }

    /// Whether there is anything in the folder that a backup would not have,
    /// although Git does not ignore it: see `work_at`.
    pub(super) async fn has_work_apart(&self) -> Result<bool> {
        let home = Git::new(self.home());
        let apart = home.repositories_apart().await?;
        Ok(!apart.is_empty() || !home.noted_submodules().await?.is_empty())
    }

    /// Repositories that have their history with them, and what is not committed
    /// in the submodules at the places where something is written. Of both, a
    /// backup only has the name of a commit.
    async fn work_at(&self, writes: &HashSet<Written>) -> Result<Vec<String>> {
        let home = Git::new(self.home());
        let mut work = home.repositories_apart().await?;
        let noted = home.noted_submodules().await?;
        let in_the_way = noted.iter().filter(|one| {
            // In doubt, large and small letters are the same.
            let (own, below) = (one.path.to_lowercase(), format!("{}/", one.path));
            let below = below.to_lowercase();
            writes.iter().any(|it| {
                let path = it.path.to_lowercase();
                (path == own && !it.submodule) || path.starts_with(&below)
            })
        });
        let lost = home.lost_in(in_the_way).await?;
        work.extend(lost.work);
        work.extend(lost.ignored);
        Ok(work)
    }

    /// Refuses to write over anything that is only here. `mine` comes from
    /// `only_here`.
    pub(super) async fn refuse_writing(
        &self,
        mine: &[String],
        writes: HashSet<Written>,
    ) -> Result<()> {
        let work = self.work_at(&writes).await?;
        self.refuse_replacing(mine, writes.clone(), REPLACES)
            .await?;
        self.refuse_replacing(&work, writes, LOSES).await
    }

    /// The same content again is no loss.
    async fn refuse_replacing(
        &self,
        mine: &[String],
        writes: HashSet<Written>,
        code: &'static str,
    ) -> Result<()> {
        if mine.is_empty() {
            return Ok(());
        }
        // Then `.ENV` is the same file as `.env`.
        let fold = self.config_flag("core.ignorecase").await?;
        let home = self.home().to_owned();
        let mine = Mine::new(mine, fold);
        let look = move || {
            let touching = writes.into_iter().filter(|one| mine.is_touched(&one.path));
            let mut lost = Vec::new();
            let mut same = Vec::new();
            for one in touching {
                match there(&home, &one.path) {
                    There::File => same.push(one),
                    There::Above(file) => lost.push(file),
                    There::Folder if !one.submodule => lost.push(format!("{}/", one.path)),
                    There::Folder | There::Free => {}
                }
            }
            (lost, same)
        };
        let found = tokio::task::spawn_blocking(look).await;
        let (mut lost, same) =
            found.map_err(|error| EngineError::new("io_failed", error.to_string()))?;
        let paths: Vec<String> = same.iter().map(|one| one.path.clone()).collect();
        let now = Git::new(self.home()).content_ids(&paths).await?;
        let other = same
            .into_iter()
            .zip(now)
            .filter(|(one, now)| one.id != *now);
        lost.extend(other.map(|(one, _)| one.path));
        match named(lost) {
            Some(names) => Err(EngineError::new(code, names)),
            None => Ok(()),
        }
    }

    /// How Git names the content of these files, one for each. Empty for one
    /// that cannot be read.
    async fn content_ids(&self, paths: &[String]) -> Result<Vec<String>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        // One name in each line, so a line break in a name would make two.
        if !paths.iter().any(|path| path.contains('\n')) {
            let list = paths.join("\n") + "\n";
            let args = ["hash-object", "--stdin-paths"];
            let output = self.run_with_input(&args, list.as_bytes()).await;
            let text = String::from_utf8_lossy(&output.unwrap_or_default()).into_owned();
            let ids: Vec<String> = text.lines().map(str::to_owned).collect();
            if ids.len() == paths.len() {
                return Ok(ids);
            }
        }
        let mut ids = Vec::new();
        for path in paths {
            let id = self.line(&["hash-object", "--", path]).await;
            ids.push(id.unwrap_or_default());
        }
        Ok(ids)
    }
}

/// Whether something would be missed without this folder. Links are not, such as
/// those to the skill pack, and neither is what can be made again.
fn holds_files(folder: &Path) -> bool {
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        if is_generated(&name) {
            continue;
        }
        // Nobody knows what is in a folder that cannot be read.
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return true;
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => waiting.push(entry.path()),
                Ok(kind) if kind.is_symlink() => {}
                _ => return true,
            }
        }
    }
    false
}

/// For a message: the first names, and how many more there are.
pub(super) fn named(mut names: Vec<String>) -> Option<String> {
    names.sort();
    names.dedup();
    let more = names.len().saturating_sub(SHOWN);
    names.truncate(SHOWN);
    let list = names.join(", ");
    match (names.is_empty(), more) {
        (true, _) => None,
        (false, 0) => Some(list),
        (false, more) => Some(format!("{list} … (+{more})")),
    }
}

/// Lines such as `:100644 100644 <old> <new> M`, each followed by a path.
fn read_raw(output: &[u8], new: bool) -> Vec<Written> {
    let text = String::from_utf8_lossy(output);
    let mut fields = text.split('\0');
    let mut found = Vec::new();
    while let (Some(about), Some(path)) = (fields.next(), fields.next()) {
        let words: Vec<&str> = about.trim_start_matches(':').split(' ').collect();
        let [old_mode, new_mode, old, now, _] = words[..] else {
            continue;
        };
        let (mode, id) = if new {
            (new_mode, now)
        } else {
            (old_mode, old)
        };
        found.push(Written {
            path: path.to_owned(),
            id: id.to_owned(),
            submodule: mode == "160000",
        });
    }
    found
}

/// The entries of `only_here`, to be found quickly.
struct Mine {
    entries: BTreeSet<String>,
    fold: bool,
}

impl Mine {
    fn new(entries: &[String], fold: bool) -> Self {
        let entries = entries.iter().map(|entry| folded(entry, fold)).collect();
        Mine { entries, fold }
    }

    /// Whether writing this path can meet one of them: it is the same, is in
    /// one, or one of them is in it.
    fn is_touched(&self, path: &str) -> bool {
        let path = folded(path, self.fold);
        let has = |name: &str| self.entries.contains(name);
        let mut above = path.match_indices('/').map(|(at, _)| at);
        let within = above.any(|at| has(&path[..at]) || has(&path[..=at]));
        let below = format!("{path}/");
        let first = self.entries.range(below.clone()..).next();
        within || has(&path) || first.is_some_and(|name| name.starts_with(&below))
    }
}

fn folded(text: &str, fold: bool) -> String {
    if fold {
        text.to_lowercase()
    } else {
        text.to_owned()
    }
}

fn there(home: &Path, path: &str) -> There {
    let mut place = PathBuf::from(home);
    let mut parts = path.split('/').peekable();
    let mut known = String::new();
    while let Some(part) = parts.next() {
        place.push(part);
        known.push_str(part);
        let Ok(info) = std::fs::symlink_metadata(&place) else {
            return There::Free;
        };
        if info.is_symlink() {
            return There::Free;
        }
        match (parts.peek().is_some(), info.is_dir()) {
            (true, true) => known.push('/'),
            (true, false) => return There::Above(known),
            (false, true) => return There::Folder,
            (false, false) => return There::File,
        }
    }
    There::Free
}
