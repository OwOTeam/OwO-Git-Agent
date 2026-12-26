//! Carries out a command in a copy of the repository, to show beforehand what
//! it does. The copy borrows the commits and has files of its own.
//!
//! The command comes from an agent and nobody has agreed to it yet. So nothing
//! in it may start another program. `trial` lists what is known to be harmless;
//! everything else is not rehearsed, before anything else happens with it. The
//! copy only takes over settings that are known to be harmless, too.

mod about;
mod apart;
mod basis;
mod contact;
mod copy;
mod ignored;
mod moment;
mod paths;
mod seal;
mod stage;

pub use about::{About, ONLY_IN_A_FOLDER, is_apart};
pub(crate) use moment::stamp;
pub use paths::Reach;

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{Effect, Operation, Parts, brings_nothing, effect, parts};
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::trial;

use super::Git;
use super::run::Network;
use crate::error::Result;
use stage::Stage;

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
/// Options in front of the command that do the same.
const BRINGS_PROGRAMS: [&str; 3] = ["-c", "--config-env", "--exec-path"];
/// They change what no picture shows: other folders, settings, or the old records
/// of Git, which lead to commits that nothing else leads to.
const OUT_OF_SIGHT: [&str; 11] = [
    "config",
    "gc",
    "maintenance",
    "pack-refs",
    "prune",
    "prune-packed",
    "reflog",
    "repack",
    "sparse-checkout",
    "submodule",
    "worktree",
];

/// What became of a command in the copy.
enum Tried {
    Fine,
    /// In the words of Git. It can also have stopped halfway.
    Fails(String),
    /// It has changed how Git works there, so nobody can rely on the rest.
    Strange,
}

/// A command as an agent gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    pub args: Vec<String>,
    pub folder: PathBuf,
    pub input: Vec<u8>,
    /// An editor is set. It is a program that Git would start.
    pub editor: bool,
}

impl Wish {
    /// The words of the command, and those of the list that `update-ref` reads.
    pub fn words(&self) -> Vec<String> {
        let mut words = self.args.clone();
        if parts(&self.args).is_some_and(|parts| parts.name == "update-ref") {
            let list = String::from_utf8_lossy(&self.input);
            let named = list.split(|c: char| c.is_whitespace() || c == '\0');
            let named = named.filter(|word| !word.is_empty());
            words.extend(named.map(str::to_owned));
        }
        words
    }
}

impl Git {
    /// `None` if the command is not about this folder of the project.
    pub async fn rehearse_wish(&self, wish: &Wish) -> Result<Option<Rehearsal>> {
        let found = self.rehearse_row(std::slice::from_ref(wish)).await?;
        Ok(found.map(|(rehearsal, _)| rehearsal))
    }

    /// Several commands, one after the other in the same copy. Says how many of
    /// them are shown: not those after one that cannot be tried out there.
    pub async fn rehearse_row(&self, wishes: &[Wish]) -> Result<Option<(Rehearsal, usize)>> {
        let Some((wish, others)) = wishes.split_first() else {
            return Ok(None);
        };
        let Some(Parts { name, rest, .. }) = parts(&wish.args) else {
            return Ok(None);
        };
        let Some(inside) = self.inside_of(wish).await else {
            return Ok(None);
        };
        self.spare_apart(&inside, wish).await?;
        let before = self.moment().await?;
        let still = |why: &str| Git::still(&before, Some(why));
        if let Some(why) = self.why_not_tried(wish, &inside).await? {
            return Ok(Some((still(why), 0)));
        }
        let operation = effect(&wish.args);
        let words = trial::read(name, rest).map_or(Vec::new(), |read| read.words);
        match operation {
            Effect::Does(Operation::Push) => {
                return Ok(Some((self.rehearse_push(rest, before).await?, 1)));
            }
            Effect::Does(Operation::Fetch) => {
                return Ok(Some((self.rehearse_fetch(rest, before).await?, 1)));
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
            let (now, fails) = self.fetched(&[], None, &before).await?;
            if fails.is_some() {
                let fails = fails.map(|refused| refused.detail);
                let still = Git::still(&before, None);
                return Ok(Some((Rehearsal { fails, ..still }, 1)));
            }
            start.pointers = now.pointers;
        }
        let Some(stage) = self.stage_for_trial(&start).await? else {
            return Ok(Some((still("too_large"), 0)));
        };
        let (name, rest) = without_contact(name, rest, &words);
        let mut tried = self
            .try_in(&stage, (name, &rest), &inside, &wish.input)
            .await?;
        let mut shown = 1;
        for next in others {
            // The shell does not go on after a failure either.
            let (Tried::Fine, Some(parts)) = (&tried, parts(&next.args)) else {
                break;
            };
            let Some(inside) = self.follows(next).await? else {
                break;
            };
            let words = (parts.name, parts.rest);
            tried = self.try_in(&stage, words, &inside, &next.input).await?;
            shown += 1;
        }
        if matches!(tried, Tried::Strange) {
            return Ok(Some((still("unfamiliar"), 0)));
        }
        let after = stage.git.moment().await?;
        let mut rehearsal = self.outcome(stage, &before, after).await?;
        rehearsal = ignored::with_deleted(rehearsal, deleted);
        if let Tried::Fails(why) = tried
            && rehearsal.conflicts.is_empty()
        {
            rehearsal.fails = Some(why);
        }
        Ok(Some((rehearsal, shown)))
    }

    /// Runs one command in the copy.
    async fn try_in(
        &self,
        stage: &Stage,
        (name, rest): (&str, &[String]),
        inside: &Path,
        input: &[u8],
    ) -> Result<Tried> {
        let here = self.path().to_string_lossy();
        let there = stage.path();
        let translate = |word: &String| word.replace(here.as_ref(), &there);
        let mut args = vec![name.to_owned()];
        args.extend(rest.iter().map(translate));

        let at = stage.git.below(inside);
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let quiet = [("GIT_LITERAL_PATHSPECS", "0")];
        let since = stage.visited().await?.len();
        let sealed = stage.git.seal().await?;
        let output = at
            .execute(&words, Some(input), &quiet, Network::None)
            .await?;
        if sealed.is_none() || stage.git.seal().await? != sealed {
            tracing::warn!("a rehearsal has changed how Git works in its copy");
            return Ok(Tried::Strange);
        }
        self.spare_from(stage, name, since).await?;
        if name == "rm" {
            self.lost_with_rm(&stage.git, rest).await?.refuse()?;
        }
        Ok(match output.status.success() {
            true => Tried::Fine,
            false => {
                let failure = super::run::failure(&output);
                Tried::Fails(failure.detail.replace(&there, &here))
            }
        })
    }

    /// Where a command runs, if it can be tried out after others. Not if it talks
    /// to a remote, which knows nothing of the copy, or deletes files that the
    /// copy does not have.
    async fn follows(&self, wish: &Wish) -> Result<Option<PathBuf>> {
        use Operation::{Clean, Fetch, Pull, Push};
        let alone = [Clean, Fetch, Pull, Push].map(Effect::Does);
        if alone.contains(&effect(&wish.args)) {
            return Ok(None);
        }
        let Some(inside) = self.inside_of(wish).await else {
            return Ok(None);
        };
        if self.why_not_tried(wish, &inside).await?.is_some() {
            return Ok(None);
        }
        self.spare_apart(&inside, wish).await?;
        Ok(Some(inside))
    }

    /// Why a command is not tried out, as a word for the interface. `inside` is
    /// where it runs. Reads only a little, and starts nothing of the command.
    async fn why_not_tried(&self, wish: &Wish, inside: &Path) -> Result<Option<&'static str>> {
        let Some(Parts {
            options,
            name,
            rest,
        }) = parts(&wish.args)
        else {
            return Ok(None);
        };
        let editor = wish.editor && trial::opens_editor(name, rest);
        let read = trial::read(name, rest);
        let Some(read) = read.filter(|_| !editor && brings_nothing(options)) else {
            let brings = |word: &String| {
                let option = word.split('=').next().unwrap_or_default();
                BRINGS_PROGRAMS.contains(&option)
            };
            let starts = |word: &String| {
                word.starts_with("--receive")
                    || STARTS_PROGRAMS
                        .iter()
                        .any(|option| word.starts_with(option))
            };
            let what = rest.iter().find(|word| !word.starts_with('-'));
            let what = what.map_or("", String::as_str);
            let programs = name.starts_with('!')
                || matches!(name, "filter-branch" | "bisect")
                || (name == "submodule" && matches!(what, "foreach" | "update"));
            return Ok(Some(
                if editor || programs || options.iter().any(brings) || rest.iter().any(starts) {
                    "starts_programs"
                } else if OUT_OF_SIGHT.contains(&name) && (name, what) != ("submodule", "add") {
                    "out_of_sight"
                } else {
                    "unfamiliar"
                },
            ));
        };
        let contacts = [Operation::Push, Operation::Fetch, Operation::Pull].map(Effect::Does);
        if contacts.contains(&effect(&wish.args)) && !self.is_known_place(&read.words).await? {
            return Ok(Some("unfamiliar"));
        }
        if !self.goes_on_quietly().await? {
            return Ok(Some("starts_programs"));
        }
        // Before anybody has agreed, nothing is written outside of the copy.
        if self.reach(&self.path().join(inside), &wish.args).await? != Reach::Project {
            return Ok(Some("unfamiliar"));
        }
        Ok(None)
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
