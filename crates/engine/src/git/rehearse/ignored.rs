//! What a command of an agent would do to files that Git ignores. The copy does
//! not have them, so a preview would not show it.

use std::collections::HashSet;
use std::path::Path;

use owo_git_domain::git_command::{Effect, Operation, effect, parts};
use owo_git_domain::rehearsal::{Rehearsal, Touched};
use owo_git_domain::trial;

use super::stage::Stage;
use crate::error::{EngineError, Result};
use crate::git::run::{Network, success};
use crate::git::spare::{Writes, Written, named};
use crate::git::{Git, Wish};

const REPLACES: &str = "git_would_replace_ignored";
const DELETES: &str = "git_would_delete_ignored";

/// Whether an operation can write or delete files that nobody named.
pub(super) fn reaches_files(operation: Operation) -> bool {
    use Operation::{Branch, Commit, Fetch, Push, Stage, Tag};
    !matches!(operation, Stage | Commit | Branch | Tag | Fetch | Push)
}

impl Git {
    /// For a command that is carried out without a preview. Refuses it for the
    /// same reasons as the preview does. What cannot be tried out passes.
    pub async fn spares_ignored(&self, wish: &Wish) -> Result<()> {
        let operation = match effect(&wish.args) {
            Effect::Does(operation) => operation,
            Effect::Unknown => Operation::Other,
            Effect::Looks => return Ok(()),
        };
        let trees = parts(&wish.args).is_some_and(|parts| parts.name == "worktree");
        let none = !trees && self.only_here().await?.is_empty();
        if none || !reaches_files(operation) {
            return Ok(());
        }
        match self.rehearse_wish(wish).await {
            Err(error) if error.spares_ignored() => Err(error),
            _ => Ok(()),
        }
    }

    /// After the command `name` ran in the copy: everything it has written there,
    /// also what it took away again on its way.
    pub(super) async fn spare_from(&self, stage: &Stage, name: &str, since: usize) -> Result<()> {
        let mine = self.only_here().await?;
        if mine.is_empty() {
            return Ok(());
        }
        let copy = &stage.git;
        let now = copy.snapshot().await?;
        let mut all: HashSet<Written> = HashSet::new();
        let ends = Writes::Between(stage.files(), &now);
        all.extend(copy.written(&ends).await?);
        // Only these go from commit to commit. A branch can also move without
        // any file being written.
        let on_the_way = match name {
            "rebase" | "cherry-pick" | "revert" => stage.visited().await?.split_off(since),
            _ => Vec::new(),
        };
        for (from, to) in on_the_way {
            all.extend(copy.written(&Writes::Between(&from, &to)).await?);
        }
        // There were none in the copy, so the command has made these.
        let args = ["ls-files", "-z", "--others", "--ignored"];
        let hidden = [&args[..], &["--exclude-standard"]].concat();
        let hidden = copy.run(&hidden).await?;
        let hidden = String::from_utf8_lossy(&hidden).into_owned();
        let names = hidden.split('\0').filter(|name| !name.is_empty());
        all.extend(copy.as_written(names.map(str::to_owned).collect()).await?);
        self.refuse_replacing(&mine, all).await
    }

    /// Removing a further folder of the project takes ignored files along, even
    /// without `--force`. With it, everything that is in no commit goes as well.
    pub(super) async fn spare_worktree(&self, from: &Path, rest: &[String]) -> Result<()> {
        let [what, names @ ..] = rest else {
            return Ok(());
        };
        let name = names.iter().rfind(|word| !word.starts_with('-'));
        let (Some(name), "remove") = (name, what.as_str()) else {
            return Ok(());
        };
        let Some(folder) = self.worktree_named(from, name).await? else {
            return Ok(());
        };
        let there = Git::new(folder);
        let mut lost = there.only_here().await?;
        let args = ["status", "--porcelain=v1", "-z", "--no-renames"];
        let open = [&args[..], &["--untracked-files=all"]].concat();
        let open = String::from_utf8_lossy(&there.run(&open).await?).into_owned();
        // Two letters and a space come before each name.
        let open = open.split('\0').filter_map(|entry| entry.get(3..));
        lost.extend(open.map(str::to_owned));
        match named(lost) {
            Some(names) => Err(EngineError::new(DELETES, names)),
            None => Ok(()),
        }
    }

    /// Ignored files that `git clean -x` deletes, as Git says itself. Refuses if
    /// some of them cannot be made again. `inside` is where the command runs.
    pub(super) async fn cleaned(&self, inside: &Path, rest: &[String]) -> Result<Vec<String>> {
        let read = trial::read("clean", rest);
        if !read.is_some_and(|read| read.letters.contains(['x', 'X'])) {
            return Ok(Vec::new());
        }
        // Only looks. All options are known here, and the last word counts.
        let end = rest.iter().position(|word| word == "--");
        let (options, paths) = rest.split_at(end.unwrap_or(rest.len()));
        let mut args = vec!["-c", "core.fsmonitor=false", "clean"];
        let loud: Vec<String> = options
            .iter()
            .filter_map(|word| without_quiet(word))
            .collect();
        args.extend(loud.iter().map(String::as_str));
        args.push("--dry-run");
        args.extend(paths.iter().map(String::as_str));
        let env = [("GIT_LITERAL_PATHSPECS", "0")];
        let output = self.below(inside);
        let output = output.execute(&args, None, &env, Network::None).await?;
        let said = String::from_utf8_lossy(&success(output)?).into_owned();
        let place = inside.to_string_lossy().replace('\\', "/");
        let removed: Vec<String> = said
            .lines()
            .filter_map(|line| line.strip_prefix("Would remove "))
            .map(|name| from_the_top(&place, name))
            .collect();
        let goes = |path: &String| {
            let within = |a: &str, b: &str| b.ends_with('/') && a.starts_with(b);
            // Git writes names with special letters in quotation marks.
            let hit = |name: &String| {
                name == path || within(path, name) || within(name, path) || name.contains('"')
            };
            removed.iter().any(hit)
        };
        let lost = self.only_here().await?.into_iter().filter(goes);
        if let Some(names) = named(lost.collect()) {
            return Err(EngineError::new(DELETES, names));
        }
        let all = self.ignored_files().await?;
        Ok(all.into_iter().filter(goes).collect())
    }
}

/// Git names what it removes as seen from `place`, also with `../`.
fn from_the_top(place: &str, name: &str) -> String {
    let mut path: Vec<&str> = Vec::new();
    for part in place.split('/').chain(name.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            part => path.push(part),
        }
    }
    let end = if name.ends_with('/') { "/" } else { "" };
    path.join("/") + end
}

/// `-q` would keep Git from naming anything. After `e` comes a pattern.
fn without_quiet(word: &str) -> Option<String> {
    match word.strip_prefix('-') {
        Some("-quiet") => None,
        Some(letters) if !letters.starts_with('-') => {
            let end = letters.find('e').unwrap_or(letters.len());
            let kept = letters[..end].replace('q', "") + &letters[end..];
            (!kept.is_empty()).then(|| format!("-{kept}"))
        }
        _ => Some(word.to_owned()),
    }
}

/// Ignored files are not in the copy, but their deletion belongs to the result.
pub(super) fn with_deleted(mut rehearsal: Rehearsal, names: Vec<String>) -> Rehearsal {
    rehearsal.files_total += names.len();
    rehearsal.deleted_total += names.len();
    let names = names.into_iter().map(|path| Touched { kind: 'D', path });
    rehearsal.files.extend(names);
    rehearsal
        .files
        .truncate(owo_git_domain::rehearsal::LISTED_FILES);
    rehearsal
}

impl EngineError {
    /// Whether something was refused to keep files that Git ignores.
    pub fn spares_ignored(&self) -> bool {
        [REPLACES, DELETES].contains(&self.code)
    }
}
