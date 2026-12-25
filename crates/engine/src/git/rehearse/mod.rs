//! Carries out a command in a copy of the repository, to show beforehand what
//! it does. The copy borrows the commits and has files of its own.
//!
//! The command comes from an agent and nobody has agreed to it yet. So nothing
//! in it may start another program. `trial` lists what is known to be harmless;
//! everything else is not rehearsed, before anything else happens with it. The
//! copy only takes over settings that are known to be harmless, too.

mod basis;
mod contact;
mod copy;
mod ignored;
mod moment;
mod paths;
mod seal;
mod stage;

pub(crate) use moment::stamp;
pub use paths::Reach;

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{Effect, Operation, Parts, effect, parts};
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::trial;
use tokio::process::Command;

use super::Git;
use super::run::{Network, base_command, success};
use crate::error::Result;

/// Writing more files than this takes longer than anybody wants to wait.
const MOST_FILES: usize = 30_000;
/// Beginnings of options that start a program, or need a person at an editor.
/// Only for the words of the explanation: `trial` decides.
const STARTS_PROGRAMS: [&str; 9] = [
    "-x",
    "--exe",
    "-i",
    "--interactive",
    "-p",
    "--patch",
    "-e",
    "--edit",
    "--upload",
];
/// A command as an agent gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    pub args: Vec<String>,
    pub folder: PathBuf,
    pub input: Vec<u8>,
    /// It brought an editor of its own, which would be a program to start.
    pub editor: bool,
}

impl Git {
    /// Where a command runs. `None` if it is about another repository.
    pub async fn folder_of(&self, wish: &Wish) -> Option<PathBuf> {
        let options = parts(&wish.args).map_or(&[][..], |parts| parts.options);
        let inside = self.place_in(options, &wish.folder).await?;
        Some(self.path().join(inside))
    }

    /// `None` if the command is about another repository.
    pub async fn rehearse_wish(&self, wish: &Wish) -> Result<Option<Rehearsal>> {
        let Some(Parts {
            options,
            name,
            rest,
        }) = parts(&wish.args)
        else {
            return Ok(None);
        };
        let Some(inside) = self.place_in(options, &wish.folder).await else {
            return Ok(None);
        };
        let before = self.moment().await?;
        let operation = effect(&wish.args);
        let still = |why: &str| Git::still(&before, Some(why));
        let own_settings = options.iter().any(|word| {
            matches!(word.as_str(), "-c" | "--config-env") || word.starts_with("--config-env=")
        });
        if name == "worktree" {
            self.spare_worktree(&inside, rest).await?;
        }
        let programs = name.starts_with('!')
            || matches!(name, "filter-branch" | "bisect" | "submodule" | "worktree");
        let starts = |word: &String| {
            word.starts_with("--receive")
                || STARTS_PROGRAMS
                    .iter()
                    .any(|option| word.starts_with(option))
        };
        let Some(others) = trial::read(name, rest)
            .map(|read| read.words)
            .filter(|_| !wish.editor && !own_settings)
        else {
            let named = wish.editor || own_settings || programs || rest.iter().any(starts);
            return Ok(Some(still(if named {
                "starts_programs"
            } else {
                "unfamiliar"
            })));
        };
        let contacts = [Operation::Push, Operation::Fetch, Operation::Pull].map(Effect::Does);
        if contacts.contains(&operation) && !self.is_known_place(&others).await? {
            return Ok(Some(still("unfamiliar")));
        }
        if !self.goes_on_quietly().await? {
            return Ok(Some(still("starts_programs")));
        }
        // Before anybody has agreed, nothing is written outside of the copy.
        if self.reach(&self.path().join(&inside), &wish.args).await? != Reach::Project {
            return Ok(Some(still("unfamiliar")));
        }
        match operation {
            Effect::Does(Operation::Push) => {
                return Ok(Some(self.rehearse_push(rest, before).await?));
            }
            Effect::Does(Operation::Fetch) => {
                return Ok(Some(self.rehearse_fetch(rest, before).await?));
            }
            _ => {}
        }
        let deleted = match name {
            "clean" => self.cleaned(&inside, rest).await?,
            _ => Vec::new(),
        };
        // A pull is a fetch, and then a merge or a rebase of what came.
        let mut start = before.clone();
        if operation == Effect::Does(Operation::Pull) {
            let (now, fails) = self.fetched(&[], &before).await?;
            if fails.is_some() {
                return Ok(Some(Rehearsal {
                    fails: fails.map(|refused| refused.detail),
                    ..Git::still(&before, None)
                }));
            }
            start.pointers = now.pointers;
        }
        let Some(stage) = self.stage_for_trial(&start).await? else {
            return Ok(Some(still("too_large")));
        };
        let (name, rest) = without_contact(name, rest, &others);
        let here = self.path().to_string_lossy();
        let there = stage.path();
        let translate = |word: &String| word.replace(here.as_ref(), &there);
        let mut args = vec![name.to_owned()];
        args.extend(rest.iter().map(translate));

        let at = stage.git.below(&inside);
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let quiet = [("GIT_LITERAL_PATHSPECS", "0")];
        let since = stage.visited().await?.len();
        let sealed = stage.git.seal().await?;
        let output = at
            .execute(&words, Some(&wish.input), &quiet, Network::None)
            .await?;
        if sealed.is_none() || stage.git.seal().await? != sealed {
            tracing::warn!("a rehearsal has changed how Git works in its copy");
            return Ok(Some(still("unfamiliar")));
        }
        self.spare_from(&stage, name, since).await?;
        let after = stage.git.moment().await?;
        let mut rehearsal = self.outcome(stage, &before, after).await?;
        rehearsal = ignored::with_deleted(rehearsal, deleted);
        if !output.status.success() && rehearsal.conflicts.is_empty() {
            let failure = super::run::failure(&output);
            rehearsal.fails = Some(failure.detail.replace(&there, &here));
        }
        Ok(Some(rehearsal))
    }

    /// Whether a command talks to a remote of the project, or to the project
    /// itself. Another address could lead anywhere.
    async fn is_known_place(&self, others: &[&str]) -> Result<bool> {
        let Some(place) = others.first() else {
            return Ok(true);
        };
        let remotes = self.line(&["remote"]).await?;
        Ok(*place == "." || remotes.lines().any(|remote| remote == *place))
    }

    /// An unfinished rebase can have programs in its list of steps.
    pub async fn goes_on_quietly(&self) -> Result<bool> {
        let mut found = Vec::new();
        for name in ["rebase-merge/git-rebase-todo", "rebase-merge/strategy"] {
            let path = self.line(&["rev-parse", "--git-path", name]).await?;
            let text = tokio::fs::read(self.path().join(path)).await;
            found.push(String::from_utf8_lossy(&text.unwrap_or_default()).into_owned());
        }
        Ok(trial::goes_on_quietly(&found[0], &found[1]))
    }

    /// Whether a command is about this project, but not from one of its folders:
    /// it names the folder of Git itself, or that of another work tree. What it
    /// does could be neither shown nor backed up.
    pub async fn is_misplaced(&self, wish: &Wish) -> bool {
        let options = parts(&wish.args).map_or(&[][..], |parts| parts.options);
        let shared = ["--git-common-dir"];
        let theirs = place(options, &wish.folder, &shared).await;
        let ours = place(&[], self.path(), &shared).await;
        if theirs.is_none() || theirs != ours {
            return false;
        }
        let both = ["--show-toplevel", "--absolute-git-dir"];
        let Some(meant) = place(options, &wish.folder, &both).await else {
            return true;
        };
        // Without the options, the folder has to say the same about itself.
        place(&[], &meant[0], &both).await.as_ref() != Some(&meant)
    }

    /// The folder inside of the project in which the command works.
    async fn place_in(&self, options: &[String], folder: &Path) -> Option<PathBuf> {
        let mut command = located(options, folder)?;
        command.args(["rev-parse", "--show-toplevel", "--show-prefix"]);
        let output = success(command.output().await.ok()?).ok()?;
        let text = String::from_utf8_lossy(&output).into_owned();
        let (top, prefix) = text.split_once('\n')?;
        let own = self.path().canonicalize().ok()?;
        (Path::new(top).canonicalize().ok()? == own).then(|| prefix.trim_end().into())
    }
}

/// Git in `folder`, with only those options that say where, in the order in
/// which they came.
fn located(options: &[String], folder: &Path) -> Option<Command> {
    let mut command = base_command(Some(folder));
    let mut words = options.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-C" | "--git-dir" | "--work-tree" => {
                command.arg(word).arg(words.next()?);
            }
            "-c" | "--namespace" | "--config-env" | "--exec-path" => {
                words.next();
            }
            word if word.starts_with("--git-dir=") || word.starts_with("--work-tree=") => {
                command.arg(word);
            }
            _ => {}
        }
    }
    Some(command)
}

/// The real folders that Git names there. `None` if one of them is missing.
async fn place(options: &[String], folder: &Path, which: &[&str]) -> Option<Vec<PathBuf>> {
    let mut command = located(options, folder)?;
    // Some come relative to the folder in which Git runs, after every `-C`.
    command.args(["rev-parse", "--path-format=absolute"]);
    command.args(which);
    let output = success(command.output().await.ok()?).ok()?;
    let text = String::from_utf8_lossy(&output).into_owned();
    let found: Vec<PathBuf> = text
        .lines()
        .filter_map(|line| Path::new(line).canonicalize().ok())
        .collect();
    (found.len() == which.len()).then_some(found)
}

/// The copy cannot reach the remote. What came before is already in it.
fn without_contact<'a>(
    name: &'a str,
    rest: &'a [String],
    others: &[&str],
) -> (&'a str, Vec<String>) {
    if name != "pull" {
        return (name, rest.to_vec());
    }
    let from = match others {
        [remote, branch] => format!("refs/remotes/{remote}/{branch}"),
        _ => "@{upstream}".to_owned(),
    };
    let has = |word: &str| rest.iter().any(|other| other == word);
    if has("--rebase") || has("-r") {
        return ("rebase", vec![from]);
    }
    let options = rest
        .iter()
        .filter(|word| word.starts_with("--ff") || *word == "--no-ff");
    let mut args: Vec<String> = options.cloned().collect();
    args.push(from);
    ("merge", args)
}
