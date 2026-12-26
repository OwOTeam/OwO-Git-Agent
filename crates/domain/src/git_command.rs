//! What a `git` command of an agent does: look, change something, or push.
//! Only the words of the command are read.

mod front;
mod lists;
mod moves;
mod options;
mod shell;

use serde::{Deserialize, Serialize};

use crate::hidden::revealed;
use crate::trial;

pub use front::{brings_nothing, places};
use lists::{ALONE, BRANCH_LISTS, CHANGES, LOOKING, LOOKS, TAG_LISTS, WITH_VALUE};
pub use moves::{moves, pushes_all, pushes_to, replaces};
use options::{
    changes_branches, changes_settings, changes_tags, does_more, only_reads_patch, shows_one_name,
    takes_back,
};
pub use shell::only_git;

/// Whoever decides has to see all of it. This only keeps a file of a million
/// letters from getting into the window.
const SHOWN_LETTERS: usize = 100_000;

/// Kinds of changes. The user decides for each whether it is rehearsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Stage,
    /// Moving and deleting files.
    Files,
    Commit,
    Merge,
    Rebase,
    Pick,
    Revert,
    Reset,
    /// Throwing away changes in files.
    Restore,
    Switch,
    Branch,
    Tag,
    Stash,
    Fetch,
    Pull,
    Push,
    /// Deleting files Git does not know.
    Clean,
    /// Everything that is rare, such as `update-ref` and `worktree`.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Changes nothing, so there is no before and after.
    Looks,
    Does(Operation),
    /// Not a command of Git. It can be a short name the user has defined.
    Unknown,
}

/// What the user wants to see before it happens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rehearsing {
    /// Without it, agents act at once, whatever is chosen below.
    pub on: bool,
    /// Operations that are carried out at once.
    pub without: Vec<Operation>,
}

impl Default for Rehearsing {
    fn default() -> Self {
        Rehearsing {
            on: true,
            without: Vec::new(),
        }
    }
}

impl Rehearsing {
    pub fn wants(&self, operation: Operation) -> bool {
        self.on && !self.without.contains(&operation)
    }
}

/// A command, split into the options for Git itself and the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts<'a> {
    pub options: &'a [String],
    pub name: &'a str,
    pub rest: &'a [String],
}

pub fn parts(args: &[String]) -> Option<Parts<'_>> {
    let mut at = 0;
    while let Some(word) = args.get(at) {
        let option = word.split('=').next().unwrap_or_default();
        // An option that is not known could take the next word with it. Then
        // the name of the command is not certain, and the option stands for it.
        if !word.starts_with('-') || !(WITH_VALUE.contains(&option) || ALONE.contains(&option)) {
            let (options, rest) = (&args[..at], &args[at + 1..]);
            let name = word.as_str();
            return Some(Parts {
                options,
                name,
                rest,
            });
        }
        at += if WITH_VALUE.contains(&word.as_str()) {
            2
        } else {
            1
        };
    }
    None
}

/// The command the way people type it, for showing it.
pub fn written(args: &[String]) -> String {
    let words = args.iter().map(|word| {
        let plain = |c: char| c.is_alphanumeric() || "-_./:=@~^+,%".contains(c);
        if !word.is_empty() && word.chars().all(plain) {
            word.clone()
        } else {
            format!("'{}'", word.replace('\'', r"'\''"))
        }
    });
    let line = format!("git {}", words.collect::<Vec<_>>().join(" "));
    let mut shown: String = line.chars().take(SHOWN_LETTERS).collect();
    if shown.len() < line.len() {
        shown.push_str(" … [cut off]");
    }
    revealed(&shown)
}

pub fn effect(args: &[String]) -> Effect {
    let Some(Parts { name, rest, .. }) = parts(args) else {
        // `git --version` and the like.
        return Effect::Looks;
    };
    // Only these are about help. Anywhere else, the word can be a value.
    if rest.first().is_some_and(|word| word == "--help") {
        return Effect::Looks;
    }
    let changed = changes(name, rest);
    // Behind a short name, `-h` belongs to whatever that stands for.
    let known = changed.is_some() || LOOKS.contains(&name);
    if matches!(rest, [word] if word == "-h") && known && !name.starts_with('!') {
        return Effect::Looks;
    }
    if trial::is_dry(name, rest) {
        return Effect::Looks;
    }
    match changed {
        Some(operation) => Effect::Does(operation),
        None if !LOOKS.contains(&name) => Effect::Unknown,
        // Some of those can write a file or start a program.
        None if does_more(name, rest) => Effect::Does(Operation::Other),
        None => Effect::Looks,
    }
}

/// `git checkout main a.txt` takes a file from there, but `-b` takes a name and
/// where the branch begins.
fn names_files(rest: &[String]) -> bool {
    lone_names(rest).is_some_and(|names| names.len() > 1)
}

/// The words of a `checkout` that makes no branch. `None` if it makes one.
pub fn lone_names(rest: &[String]) -> Option<Vec<&str>> {
    let makes = |word: &String| match word.strip_prefix("--") {
        Some(option) => ["orphan", "track", "detach"]
            .iter()
            .any(|one| option.starts_with(one)),
        None => word.starts_with('-') && word.contains(['b', 'B', 't', 'd']),
    };
    let names = rest
        .iter()
        .filter(|word| *word == "-" || !word.starts_with('-'));
    (!rest.iter().any(makes)).then(|| names.map(String::as_str).collect())
}

/// `None` if the command only looks, or is not known.
fn changes(name: &str, rest: &[String]) -> Option<Operation> {
    let has = |words: &[&str]| rest.iter().any(|word| words.contains(&word.as_str()));
    let first = rest.first().map(String::as_str);
    let named = rest.iter().any(|word| !word.starts_with('-'));
    Some(match name {
        "add" | "stage" | "update-index" => Operation::Stage,
        "mv" | "rm" => Operation::Files,
        "commit" => Operation::Commit,
        "merge" => Operation::Merge,
        "rebase" | "am" => Operation::Rebase,
        "cherry-pick" => Operation::Pick,
        "revert" => Operation::Revert,
        "reset" => Operation::Reset,
        "restore" => Operation::Restore,
        // Without a file it goes to another branch. One name alone can be
        // either; only the project knows.
        "checkout" if has(&["--", ".", "--ours", "--theirs"]) || names_files(rest) => {
            Operation::Restore
        }
        "checkout" | "switch" => Operation::Switch,
        // `-d -r` deletes, although `-r` alone only lists.
        "branch"
            if changes_branches(rest)
                || (named && (!has(&BRANCH_LISTS) || takes_back(rest, &BRANCH_LISTS))) =>
        {
            Operation::Branch
        }
        "tag" if changes_tags(rest) || (named && (!has(&TAG_LISTS) || takes_back(rest, &[]))) => {
            Operation::Tag
        }
        "stash" if matches!(first, Some("list" | "show" | "create")) => return None,
        "stash" => Operation::Stash,
        "fetch" => Operation::Fetch,
        "pull" => Operation::Pull,
        "push" | "send-pack" => Operation::Push,
        "clean" => Operation::Clean,
        "worktree" | "notes" | "bisect" | "reflog" | "remote" | "submodule"
            if named && !matches!(first, Some(word) if LOOKING.contains(&word)) =>
        {
            Operation::Other
        }
        "apply" if !only_reads_patch(rest) => Operation::Other,
        "symbolic-ref" if !shows_one_name(rest) => Operation::Other,
        "config" if changes_settings(rest) => Operation::Other,
        "bundle" if !matches!(first, None | Some("list-heads" | "verify")) => Operation::Other,
        _ if CHANGES.contains(&name) => Operation::Other,
        // What a short name stands for: a line for the shell.
        _ if name.starts_with('!') => Operation::Other,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn tells_looking_from_changing() {
        for line in [
            "status",
            "-C . log --oneline",
            "-c core.pager=cat diff",
            "branch",
            "branch -a",
            "branch --show-current",
            "tag -l v*",
            "stash list",
            "worktree list",
            "remote -v",
            "remote get-url origin",
            "push --dry-run",
            "clean -n",
            "commit -h",
            "symbolic-ref --short HEAD",
            "tag -n3 --sort=-creatordate",
            "log --oneline -5",
            "grep -n Other",
            "format-patch --stdout -1",
            "stash show",
            "apply --check a.patch",
            "apply --stat --summary -p1 --reverse a.patch",
            "branch --no-color --list v*",
            "interpret-trailers --parse a.txt",
            "--version",
            "merge --help",
            "config user.name",
            "config --global --get user.name",
            "config list",
            "bundle verify a.bundle",
            "branch -r --contains abc",
        ] {
            assert_eq!(effect(&words(line)), Effect::Looks, "{line}");
        }
        assert_eq!(effect(&words("ci -m x")), Effect::Unknown);
        // It can stand for `commit -m`.
        assert_eq!(effect(&words("ci -h")), Effect::Unknown);
        // Whatever `x` is, it is not certain that `status` is the command.
        assert_eq!(effect(&words("--new-option status push")), Effect::Unknown);
        assert_eq!(
            effect(&words("--attr-source status push")),
            Effect::Does(Operation::Push)
        );
        let line = ["!git push; rm x".to_owned(), "-h".to_owned()];
        assert_eq!(effect(&line), Effect::Does(Operation::Other));
        assert_eq!(effect(&line[..1]), Effect::Does(Operation::Other));
    }

    #[test]
    fn names_every_kind_of_change() {
        use Operation::*;
        for (line, operation) in [
            ("add .", Stage),
            ("mv a b", Files),
            ("rm --cached a", Files),
            ("-C /a/b commit -n -m x", Commit),
            ("merge --no-ff topic", Merge),
            ("--git-dir /a/.git rebase main", Rebase),
            ("cherry-pick abc", Pick),
            ("revert HEAD", Revert),
            ("reset --hard HEAD~1", Reset),
            ("restore a.txt", Restore),
            ("checkout -- a.txt", Restore),
            ("checkout main a.txt", Restore),
            ("checkout a.txt b.txt", Restore),
            ("checkout -t origin/topic", Switch),
            ("checkout -B topic main", Switch),
            ("checkout -b topic", Switch),
            ("switch main", Switch),
            ("branch -D topic", Branch),
            ("tag v1", Tag),
            ("stash", Stash),
            ("stash pop", Stash),
            ("fetch origin", Fetch),
            ("pull --rebase", Pull),
            ("-C . push", Push),
            ("clean -fd", Clean),
            ("update-ref refs/heads/main abc", Other),
            ("worktree remove x", Other),
            ("remote set-url origin x", Other),
            ("branch -d -r origin/x", Branch),
            ("branch -dr origin/x", Branch),
            ("branch --unset-upstream", Branch),
            ("tag -d v1", Tag),
            ("config user.name x", Other),
            ("config --unset user.name", Other),
            ("config set user.name x", Other),
            ("gc --prune=now", Other),
            ("maintenance run", Other),
            ("read-tree -u main", Other),
            ("checkout-index -a -f", Other),
            ("bundle create a.bundle HEAD", Other),
            ("apply --stat --apply a.patch", Other),
            // These words are the values of others, or taken back.
            ("branch --edit", Branch),
            ("branch --del -r origin/x", Branch),
            ("config --uns user.name", Other),
            ("symbolic-ref --del refs/x", Other),
            ("tag -m -l v1", Tag),
            ("apply --exclude --check a.patch", Other),
            ("config user.name --list", Other),
            ("bisect view reset --hard", Other),
            ("merge-file -L -p a b c", Other),
            ("symbolic-ref HEAD refs/heads/x", Other),
            ("symbolic-ref -d refs/x", Other),
            ("commit -m --help", Commit),
            ("commit -am -h", Commit),
            ("push --dry-run --no-dry-run origin main", Push),
            ("push -o -n origin main", Push),
            ("clean -f -e -n", Clean),
            ("fetch -n origin", Fetch),
            // They look, but these options write a file or start a program.
            ("ls-remote --upload-pack=evil origin", Other),
            ("grep -Oevil x", Other),
            ("difftool -x evil", Other),
            ("diff --output=file", Other),
            ("log --output file", Other),
            ("archive -o file HEAD", Other),
            ("format-patch -1", Other),
            ("format-patch --stdout --no-stdout -1", Other),
            ("branch -l --no-list x", Branch),
            ("tag -l --no-list x", Tag),
            ("apply --stat --app a.patch", Other),
            ("apply --stat --build-fake-ancestor=x a.patch", Other),
            ("interpret-trailers --in-place a.txt", Other),
        ] {
            assert_eq!(effect(&words(line)), Effect::Does(operation), "{line}");
        }
    }

    #[test]
    fn each_operation_can_be_left_out() {
        let mut wish = Rehearsing::default();
        assert!(wish.wants(Operation::Commit) && wish.wants(Operation::Stage));
        wish.without.push(Operation::Stage);
        assert!(wish.wants(Operation::Commit) && !wish.wants(Operation::Stage));
        wish.on = false;
        assert!(!wish.wants(Operation::Commit));
    }

    #[test]
    fn splits_a_command() {
        let args = words("-C sub -c a=b --no-pager merge topic --no-ff");
        let found = parts(&args).unwrap();
        assert_eq!((found.name, found.options.len()), ("merge", 5));
        assert_eq!(found.rest, ["topic", "--no-ff"]);
    }
}
