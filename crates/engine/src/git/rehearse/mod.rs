//! Carries out a command in a copy of the repository, to show beforehand what
//! it does. The copy borrows the commits and has files of its own.
//!
//! The command comes from an agent and nobody has agreed to it yet. So nothing
//! in it may start another program. `trial` lists what is known to be harmless;
//! everything else is not rehearsed, before anything else happens with it. The
//! copy only takes over settings that are known to be harmless, too.

mod contact;
mod copy;

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{Effect, Operation, Parts, effect, parts};
use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::rehearsal::{Moment, Pointer, Rehearsal, Touched, draw, moved};
use owo_git_domain::status::{ChangeKind, FileChange};
use owo_git_domain::trial;

use super::Git;
use super::run::{Network, base_command, success};
use crate::error::Result;

/// Writing more files than this takes longer than anybody wants to wait.
const MOST_FILES: usize = 30_000;
const LISTED_FILES: usize = 200;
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
    /// Whether a command is about this repository and not about another one.
    pub async fn is_meant_by(&self, wish: &Wish) -> bool {
        let options = parts(&wish.args).map_or(&[][..], |parts| parts.options);
        self.place_in(options, &wish.folder).await.is_some()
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
        let still = |why: &str| {
            let (picture, _) = draw(&before, &before, &[]);
            Rehearsal {
                before: picture.clone(),
                after: picture,
                unknown: Some(why.to_owned()),
                ..Rehearsal::default()
            }
        };
        let own_settings = options.iter().any(|word| {
            matches!(word.as_str(), "-c" | "--config-env") || word.starts_with("--config-env=")
        });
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
        match operation {
            Effect::Does(Operation::Push) => {
                return Ok(Some(self.rehearse_push(rest, before).await?));
            }
            Effect::Does(Operation::Fetch) => {
                return Ok(Some(self.rehearse_fetch(rest, before).await?));
            }
            _ => {}
        }
        // A pull is a fetch, and then a merge or a rebase of what came.
        let mut start = before.clone();
        if operation == Effect::Does(Operation::Pull) {
            let (now, fails) = self.fetched(&[], &before).await?;
            if fails.is_some() {
                let (picture, _) = draw(&before, &before, &[]);
                return Ok(Some(Rehearsal {
                    before: picture.clone(),
                    after: picture,
                    fails,
                    ..Rehearsal::default()
                }));
            }
            start.pointers = now.pointers;
        }
        let files = self.snapshot().await?;
        let listed = self
            .run(&["ls-tree", "-r", "-z", "--name-only", &files])
            .await?;
        if listed.iter().filter(|byte| **byte == 0).count() > MOST_FILES {
            return Ok(Some(still("too_large")));
        }
        let folder = tempfile::tempdir()?;
        let copy = self
            .copy_to(&folder.path().join("copy"), &files, &start)
            .await?;
        let (name, rest) = without_contact(name, rest, &others);
        let here = self.path().to_string_lossy();
        let there = copy.path().to_string_lossy().into_owned();
        let translate = |word: &String| word.replace(here.as_ref(), &there);
        let mut args = vec![name.to_owned()];
        args.extend(rest.iter().map(translate));

        let at = Git::new(copy.path().join(inside));
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let quiet = [
            // Nothing may leave the computer or come from outside.
            ("GIT_ALLOW_PROTOCOL", "none"),
            ("GIT_NO_LAZY_FETCH", "1"),
            ("GIT_LFS_SKIP_SMUDGE", "1"),
            ("GIT_LITERAL_PATHSPECS", "0"),
        ];
        let output = at
            .execute(&words, Some(&wish.input), &quiet, Network::None)
            .await?;
        let conflicts: Vec<String> = copy
            .status()
            .await?
            .conflicts
            .into_iter()
            .map(|conflict| conflict.path)
            .collect();
        let fails = (!output.status.success() && conflicts.is_empty()).then(|| {
            let failure = super::run::failure(&output);
            failure.detail.replace(&there, &here)
        });
        let after = copy.moment().await?;
        let touched = copy.touched(&files).await?;
        let commits = copy.around(&before, &after).await?;
        let (before, after) = draw(&before, &after, &commits);
        Ok(Some(Rehearsal {
            before,
            after,
            files: touched,
            conflicts,
            fails,
            unknown: None,
        }))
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
    async fn goes_on_quietly(&self) -> Result<bool> {
        let mut found = Vec::new();
        for name in ["rebase-merge/git-rebase-todo", "rebase-merge/strategy"] {
            let path = self.line(&["rev-parse", "--git-path", name]).await?;
            let text = tokio::fs::read(self.path().join(path)).await;
            found.push(String::from_utf8_lossy(&text.unwrap_or_default()).into_owned());
        }
        Ok(trial::goes_on_quietly(&found[0], &found[1]))
    }

    /// The folder inside of the project in which the command works.
    async fn place_in(&self, options: &[String], folder: &Path) -> Option<PathBuf> {
        let mut command = base_command(Some(folder));
        // Only options that say where, in the order in which they came.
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
        command.args(["rev-parse", "--show-toplevel", "--show-prefix"]);
        let output = success(command.output().await.ok()?).ok()?;
        let text = String::from_utf8_lossy(&output).into_owned();
        let (top, prefix) = text.split_once('\n')?;
        let own = self.path().canonicalize().ok()?;
        (Path::new(top).canonicalize().ok()? == own).then(|| prefix.trim_end().into())
    }

    /// Where all branches, tags and stashes point now.
    async fn moment(&self) -> Result<Moment> {
        let args = [
            "for-each-ref",
            "--format=%(objectname) %(refname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
            "refs/stash",
        ];
        let output = self.run(&args).await?;
        let text = String::from_utf8_lossy(&output);
        let pointers = text.lines().filter_map(|line| {
            let (commit, name) = line.split_once(' ')?;
            Some(Pointer {
                name: name.to_owned(),
                commit: commit.to_owned(),
            })
        });
        let status = self.status().await?;
        let list =
            |files: Vec<FileChange>| files.into_iter().take(LISTED_FILES).map(touch).collect();
        let branch = self.line(&["symbolic-ref", "--quiet", "HEAD"]).await.ok();
        let short = |name: String| name.trim_start_matches("refs/heads/").to_owned();
        Ok(Moment {
            pointers: pointers.collect(),
            head: self.head().await,
            branch: branch.map(short),
            unstaged: list(status.unstaged),
            staged: list(status.staged),
        })
    }

    async fn touched(&self, files: &str) -> Result<Vec<Touched>> {
        let now = self.snapshot().await?;
        let changes = self.changed_between(files, &now).await?;
        Ok(changes.into_iter().take(LISTED_FILES).map(touch).collect())
    }

    /// The commits both moments differ in, and the one they have in common.
    async fn around(&self, before: &Moment, after: &Moment) -> Result<Vec<Commit>> {
        let moved = moved(before, after);
        let mut tips: Vec<&str> = [&before.head, &after.head]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        for moment in [before, after] {
            let pointers = moment.pointers.iter();
            let gone = pointers.filter(|p| moved.contains(&p.name));
            // A stash is a merge with commits of its own, which say nothing.
            let gone = gone.filter(|p| p.name != "refs/stash");
            tips.extend(gone.map(|p| p.commit.as_str()));
        }
        tips.sort_unstable();
        tips.dedup();
        if tips.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec!["merge-base", "--octopus"];
        args.extend(&tips);
        let base = self.line(&args).await.ok();
        let rest = base.map(|base| format!("^{base}^@"));
        let mut args = vec!["log", "-z", LOG_FORMAT, "--topo-order", "--max-count=60"];
        args.extend(&tips);
        args.extend(rest.as_deref());
        args.push("--");
        Ok(parse_log(&self.run(&args).await?))
    }
}

fn touch(file: FileChange) -> Touched {
    let kind = match file.kind {
        ChangeKind::Added => 'A',
        ChangeKind::Modified => 'M',
        ChangeKind::Deleted => 'D',
        ChangeKind::Renamed => 'R',
        ChangeKind::Copied => 'C',
        ChangeKind::TypeChanged => 'T',
        ChangeKind::Untracked => 'U',
    };
    let path = file.path;
    Touched { kind, path }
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
