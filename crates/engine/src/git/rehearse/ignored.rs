//! What a command of an agent would do to files that Git ignores, and to other
//! repositories in the folder. The copy does not have them, so a preview would
//! not show it.

use std::collections::HashSet;
use std::path::Path;

use owo_git_domain::git_command::{Effect, Operation, Parts, effect, parts};
use owo_git_domain::rehearsal::{Rehearsal, Touched};
use owo_git_domain::trial;

use super::apart::{DELETES, LOSES, Lost};
use super::stage::Stage;
use crate::error::{EngineError, Result};
use crate::git::run::{Network, success};
use crate::git::spare::{Writes, Written};
use crate::git::{Git, Wish};

const REPLACES: &str = "git_would_replace_ignored";

/// Whether an operation can write or delete files that nobody named.
pub(super) fn reaches_files(operation: Operation) -> bool {
    use Operation::{Branch, Commit, Fetch, Push, Stage, Tag};
    !matches!(operation, Stage | Commit | Branch | Tag | Fetch | Push)
}

impl Git {
    /// Whether a command may run although nobody wants to see it beforehand. It
    /// may not if nobody can say what it does, or if no backup could bring back
    /// what it takes away. Fails for the same reasons as the preview does.
    pub async fn passes_unseen(&self, wish: &Wish) -> Result<bool> {
        let operation = match effect(&wish.args) {
            Effect::Does(operation) => operation,
            Effect::Unknown => Operation::Other,
            Effect::Looks => return Ok(true),
        };
        let Some(Parts {
            options,
            name,
            rest,
        }) = parts(&wish.args)
        else {
            return Ok(true);
        };
        let Some(inside) = self.place_in(options, &wish.folder).await else {
            return Ok(true);
        };
        if self.why_not_tried(wish, &inside).await?.is_some() {
            self.spare_apart(&inside, name, rest).await?;
            return Ok(false);
        }
        if !reaches_files(operation) {
            return Ok(true);
        }
        // Without a first commit, there is nothing to hang a backup on.
        let is_kept = self.head().await.is_some() && !self.is_too_large().await?;
        let removes_submodules = name == "rm" && self.declares_submodules();
        let nothing_hidden = !removes_submodules
            && self.only_here().await?.is_empty()
            && self.repositories_apart().await?.is_empty();
        if nothing_hidden {
            return Ok(is_kept);
        }
        let shown = self.rehearse_wish(wish).await?;
        Ok(is_kept && shown.is_none_or(|shown| shown.unknown.is_none()))
    }

    /// After the command `name` ran in the copy: everything it has written there,
    /// also what it took away again on its way.
    pub(super) async fn spare_from(&self, stage: &Stage, name: &str, since: usize) -> Result<()> {
        let mine = self.only_here().await?;
        let others = self.repositories_apart().await?;
        if mine.is_empty() && others.is_empty() {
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
        self.refuse_replacing(&mine, all.clone()).await?;
        let replaced = self.refuse_replacing(&others, all).await;
        replaced.map_err(|error| match error.code {
            REPLACES => EngineError::new(LOSES, error.detail),
            _ => error,
        })
    }

    /// Ignored files that `git clean -x` deletes, as Git says itself. Refuses if
    /// some of them cannot be made again, or if another repository goes, as with
    /// two `-f`. `inside` is where the command runs.
    pub(super) async fn cleaned(&self, inside: &Path, rest: &[String]) -> Result<Vec<String>> {
        let read = trial::read("clean", rest);
        let hidden = read.is_some_and(|read| read.letters.contains(['x', 'X']));
        let others = self.repositories_apart().await?;
        if !hidden && others.is_empty() {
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
        let place = place.trim_end_matches('/');
        let removed: Vec<String> = said
            .lines()
            .filter_map(|line| line.strip_prefix("Would remove "))
            .map(|name| match place {
                "" => name.to_owned(),
                place => format!("{place}/{name}"),
            })
            .collect();
        let goes = |path: &String| {
            let within = |a: &str, b: &str| b.ends_with('/') && a.starts_with(b);
            // Git writes names with special letters in quotation marks.
            let hit = |name: &String| {
                name == path || within(path, name) || within(name, path) || name.contains('"')
            };
            removed.iter().any(hit)
        };
        let mine = match hidden {
            true => self.only_here().await?,
            false => Vec::new(),
        };
        let lost = Lost {
            ignored: mine.into_iter().filter(goes).collect(),
            work: others.into_iter().filter(goes).collect(),
        };
        lost.refuse()?;
        if !hidden {
            return Ok(Vec::new());
        }
        let all = self.ignored_files().await?;
        Ok(all.into_iter().filter(goes).collect())
    }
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
    /// If something was refused to keep what no backup has: which files, and what
    /// an agent can do instead.
    pub fn what_is_kept(&self) -> Option<String> {
        let names = &self.detail;
        match self.code {
            DELETES => Some(format!(
                "This would delete files that Git ignores, and no backup has them: {names}. \
                 Name only what may go, or ask the user, who can run it in a terminal."
            )),
            REPLACES => Some(format!(
                "This would replace files that Git ignores, and no backup has them: {names}. \
                 Ask the user to rename or move them first."
            )),
            LOSES => Some(format!(
                "This would delete work that is in no commit and no backup: {names}. \
                 Commit it where it is or move it away first, or ask the user, who can run it \
                 in a terminal."
            )),
            _ => None,
        }
    }
}
