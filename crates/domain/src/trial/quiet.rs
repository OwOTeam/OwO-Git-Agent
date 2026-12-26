//! Commands that need no question for a reason of their own: they open no
//! editor, or they only make something new.

use super::read;
use crate::git_command::{Parts, brings_nothing, parts};

/// None of these opens an editor with the options that `known` lists.
const WITHOUT_EDITOR: [&str; 19] = [
    "add",
    "apply",
    "branch",
    "checkout",
    "clean",
    "fetch",
    "mv",
    "push",
    "remote",
    "replace",
    "reset",
    "restore",
    "rm",
    "stage",
    "stash",
    "switch",
    "symbolic-ref",
    "update-index",
    "update-ref",
];
/// Options of `git worktree add` that neither move a branch nor replace what
/// Git knows about another folder.
const NEW_FOLDER: [&str; 13] = [
    "--",
    "--checkout",
    "--detach",
    "--guess-remote",
    "--lock",
    "--no-checkout",
    "--no-guess-remote",
    "--no-track",
    "--quiet",
    "--track",
    "-b",
    "-d",
    "-q",
];

/// Whether a command can open an editor. People have set one for themselves, and
/// it only counts where Git would start it.
pub fn opens_editor(name: &str, rest: &[String]) -> bool {
    if WITHOUT_EDITOR.contains(&name) {
        return false;
    }
    let Some(read) = read(name, rest) else {
        return true;
    };
    let has = |options: &[&str]| read.options.iter().any(|option| options.contains(option));
    let says = has(&["--message", "--file"]) || read.letters.contains(['m', 'F']);
    match name {
        // `--fixup=amend:x` asks for a new message.
        "commit" if has(&["--squash"]) || read.values.iter().any(|it| it.contains(':')) => true,
        "commit" => {
            let other = has(&["--no-edit", "--reuse-message", "--fixup"]);
            !(says || other || read.letters.contains('C'))
        }
        // `-m` of a revert is a number.
        "cherry-pick" | "revert" => !has(&["--no-edit"]),
        "merge" => !(says || has(&["--no-edit", "--ff-only", "--abort", "--quit"])),
        "pull" => !has(&["--no-edit", "--ff-only"]),
        "tag" => {
            let notes = has(&["--annotate"]) || read.letters.contains('a');
            notes && !says
        }
        _ => true,
    }
}

/// Whether a command makes something new and touches nothing that is there. No
/// copy can show it, but nothing can be lost either.
pub fn only_adds(args: &[String]) -> bool {
    let Some(Parts {
        options,
        name: "worktree",
        rest,
    }) = parts(args)
    else {
        return false;
    };
    let mut words = rest.iter().map(String::as_str);
    let adds = words.next() == Some("add");
    let known = |word: &str| !word.starts_with('-') || NEW_FOLDER.contains(&word);
    adds && brings_nothing(options) && words.all(known)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn knows_where_an_editor_opens() {
        let opens = |line: &str| {
            let words = words(line);
            opens_editor(&words[0], &words[1..])
        };
        for line in [
            "add a.txt",
            "switch main",
            "reset --hard",
            "stash",
            "commit -m x",
            "commit -am x",
            "commit --amend --no-edit",
            "commit --fixup=HEAD",
            "commit -C HEAD",
            "merge --no-edit main",
            "merge -m x main",
            "revert --no-edit HEAD",
            "pull --ff-only",
            "tag v1",
            "tag -a v1 -m x",
        ] {
            assert!(!opens(line), "{line}");
        }
        for line in [
            "commit",
            "commit --amend",
            "commit --squash=HEAD",
            "commit --fixup=amend:HEAD",
            "commit --new-option -m x",
            "merge main",
            "revert -m 1 HEAD",
            "rebase --continue",
            "tag -a v1",
            "notes add",
        ] {
            assert!(opens(line), "{line}");
        }
    }

    #[test]
    fn knows_what_only_adds() {
        for line in [
            "worktree add ../x",
            "-C sub worktree add -q -b new -- ../x main",
        ] {
            assert!(only_adds(&words(line)), "{line}");
        }
        for line in [
            "worktree add --force ../x",
            "worktree add -f ../x",
            "worktree add -B main ../x",
            "worktree add --new-option ../x",
            "-c x=y worktree add ../x",
            "worktree remove ../x",
            "worktree",
            "config x y",
        ] {
            assert!(!only_adds(&words(line)), "{line}");
        }
    }
}
