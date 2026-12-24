//! What a `git` command of an agent does: look, change something, or push.
//! Only the words of the command are read.

use serde::{Deserialize, Serialize};

/// Options in front of the command that take the next word with them.
const WITH_VALUE: [&str; 7] = [
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--config-env",
    "--exec-path",
];

const SHOWN_LETTERS: usize = 2_000;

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
        if !word.starts_with('-') {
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
    line.chars().take(SHOWN_LETTERS).collect()
}

pub fn effect(args: &[String]) -> Effect {
    let Some(Parts { name, rest, .. }) = parts(args) else {
        // `git --version` and the like.
        return Effect::Looks;
    };
    let has = |words: &[&str]| rest.iter().any(|word| words.contains(&word.as_str()));
    let first = rest.first().map(String::as_str);
    let named = rest.iter().any(|word| !word.starts_with('-'));
    if has(&["-h", "--help"]) || (has(&["-n", "--dry-run"]) && takes_dry_run(name)) {
        return Effect::Looks;
    }
    Effect::Does(match name {
        "add" | "stage" | "update-index" => Operation::Stage,
        "mv" | "rm" => Operation::Files,
        "commit" => Operation::Commit,
        "merge" => Operation::Merge,
        "rebase" | "am" => Operation::Rebase,
        "cherry-pick" => Operation::Pick,
        "revert" => Operation::Revert,
        "reset" => Operation::Reset,
        "restore" => Operation::Restore,
        // Without a file it goes to another branch.
        "checkout" if has(&["--", ".", "--ours", "--theirs"]) => Operation::Restore,
        "checkout" | "switch" => Operation::Switch,
        "branch" if named && !has(&BRANCH_LISTS) => Operation::Branch,
        "tag" if named && !has(&TAG_LISTS) => Operation::Tag,
        "stash" if matches!(first, Some("list" | "show" | "create")) => return Effect::Looks,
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
        "apply" if !has(&["--check", "--stat", "--numstat", "--summary"]) => Operation::Other,
        "filter-branch" | "replace" | "symbolic-ref" | "update-ref" => Operation::Other,
        _ if LOOKS.contains(&name) => return Effect::Looks,
        _ => return Effect::Unknown,
    })
}

/// For others, `-n` means something else, such as "without hooks".
fn takes_dry_run(name: &str) -> bool {
    matches!(name, "add" | "clean" | "fetch" | "mv" | "push" | "rm")
}

const BRANCH_LISTS: [&str; 12] = [
    "-l",
    "--list",
    "-a",
    "--all",
    "-r",
    "--remotes",
    "--contains",
    "--no-contains",
    "--merged",
    "--no-merged",
    "--points-at",
    "--show-current",
];
const TAG_LISTS: [&str; 6] = [
    "-l",
    "--list",
    "-v",
    "--verify",
    "--contains",
    "--points-at",
];
/// Words after commands such as `worktree` that change nothing.
const LOOKING: [&str; 8] = [
    "exists", "get-url", "list", "log", "show", "status", "summary", "view",
];
const LOOKS: [&str; 52] = [
    "apply",
    "archive",
    "bisect",
    "blame",
    "branch",
    "bundle",
    "cat-file",
    "check-attr",
    "check-ignore",
    "check-ref-format",
    "checkout-index",
    "commit-tree",
    "config",
    "count-objects",
    "describe",
    "diff",
    "diff-files",
    "diff-index",
    "diff-tree",
    "difftool",
    "for-each-ref",
    "format-patch",
    "fsck",
    "gc",
    "grep",
    "hash-object",
    "help",
    "log",
    "ls-files",
    "ls-remote",
    "ls-tree",
    "maintenance",
    "merge-base",
    "merge-file",
    "merge-tree",
    "name-rev",
    "notes",
    "range-diff",
    "read-tree",
    "reflog",
    "remote",
    "rev-list",
    "rev-parse",
    "shortlog",
    "show",
    "show-ref",
    "status",
    "submodule",
    "tag",
    "version",
    "worktree",
    "write-tree",
];

/// Whether a line for the shell is one single command of Git. Then the
/// question about the rehearsal is enough, and there is no second one.
pub fn is_only_git(line: &str) -> bool {
    let line = line.trim();
    // Codex says how it calls the shell.
    let inner = ["/bin/bash -lc ", "bash -lc ", "/bin/sh -c ", "sh -c "]
        .iter()
        .find_map(|shell| line.strip_prefix(shell))
        .map_or(line, |rest| rest.trim().trim_matches(['\'', '"']));
    let mut quote = None;
    for letter in inner.chars() {
        match (quote, letter) {
            (None, '\'' | '"') => quote = Some(letter),
            (Some(open), _) if letter == open => quote = None,
            // Also inside of double quotes, these begin another command.
            (None | Some('"'), '$' | '`' | '\\') => return false,
            (None, ';' | '|' | '&' | '<' | '>' | '(' | ')' | '\n') => return false,
            _ => {}
        }
    }
    quote.is_none() && inner.starts_with("git ")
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
            "apply --check a.patch",
            "--version",
            "merge --help",
        ] {
            assert_eq!(effect(&words(line)), Effect::Looks, "{line}");
        }
        assert_eq!(effect(&words("ci -m x")), Effect::Unknown);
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

    #[test]
    fn a_line_with_a_second_command_is_not_only_git() {
        for line in [
            "git commit -m 'fix; done & dusted'",
            "/bin/bash -lc 'git rebase main'",
            " git push ",
        ] {
            assert!(is_only_git(line), "{line}");
        }
        for line in [
            "git add . && rm -rf x",
            "git log | sh",
            "git commit -m \"$(rm x)\"",
            "git commit -m `rm x`",
            "gitk",
            "rm x; git status",
            "git show > a",
            "git commit -m 'open",
        ] {
            assert!(!is_only_git(line), "{line}");
        }
    }
}
