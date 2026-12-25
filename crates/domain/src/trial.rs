//! Which commands may be tried out before the user has agreed to them.
//!
//! An agent has written the command. Git can start programs in many ways, such
//! as `--upload-pack`, `-x` and `-s`, it understands shortened options, and
//! `--no-dry-run` takes back a `--dry-run`. So this is a list of what is known
//! to start nothing and to stay inside of the project. Everything else is not
//! tried out, also what a later version of Git adds.

mod known;

use crate::git_command::{Parts, parts};
use crate::git_folder::{leads_there, names_repositories};
use known::KNOWN;

/// Any other name after `-s` is a program called `git-merge-<name>`.
const STRATEGIES: [&str; 6] = ["octopus", "ort", "ours", "recursive", "resolve", "subtree"];
const MOST_WORDS: usize = 2_000;
/// Options in front of the command that say where it runs, and take a value.
const PLACES: [&str; 3] = ["-C", "--git-dir", "--work-tree"];
/// Options there that change neither the result nor what is started.
const QUIET: [&str; 7] = [
    "-P",
    "-p",
    "--no-advice",
    "--no-lazy-fetch",
    "--no-optional-locks",
    "--no-pager",
    "--paginate",
];
/// What follows is a text. Of the letters, only `-m` has one.
const WRITTEN: [&str; 4] = ["--author", "--date", "--message", "--trailer"];

fn lists(all: &str, wanted: &str) -> bool {
    all.split(' ').any(|one| one == wanted)
}

/// A command of which every option is on the list.
#[derive(Debug, Default)]
pub struct Read<'a> {
    /// What is no option: names of files, branches and remotes.
    pub words: Vec<&'a str>,
    /// Values of options that can be a path, and not what somebody writes.
    pub values: Vec<&'a str>,
    pub options: Vec<&'a str>,
    pub letters: String,
}

/// Whether nothing happens, because only a trial run is asked for. That is
/// only certain if everything else is known: `-n` can be the value of another
/// option, and `--no-dry-run` takes it back.
pub fn is_dry(name: &str, rest: &[String]) -> bool {
    // For `fetch` and others, `-n` means something else.
    let short = matches!(name, "add" | "clean" | "mv" | "push" | "rm");
    (short || name == "fetch")
        && read(name, rest).is_some_and(|read| {
            read.options.contains(&"--dry-run") || (short && read.letters.contains('n'))
        })
}

/// Whether the words of a command allow a trial run. If not, nobody can say what
/// it does, so somebody has to look at it, whatever the settings are. The project
/// can be a reason against it, too, for example if it has too many files.
pub fn can_be_tried(args: &[String]) -> bool {
    parts(args).is_some_and(
        |Parts {
             options,
             name,
             rest,
         }| { brings_nothing(options) && read(name, rest).is_some() },
    )
}

/// Whether the options in front of the command only say where it runs. Others
/// bring settings along, or make names mean something else. A trial run does not
/// have them, so it would show another result.
pub fn brings_nothing(options: &[String]) -> bool {
    let mut words = options.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if PLACES.contains(&word) {
            words.next();
            continue;
        }
        let place = word
            .split_once('=')
            .is_some_and(|(option, _)| PLACES.contains(&option));
        if !place && !QUIET.contains(&word) {
            return false;
        }
    }
    true
}

/// `None` if there is anything in the command that is not on the list, or that
/// leads into the folder of Git.
pub fn read<'a>(name: &str, rest: &'a [String]) -> Option<Read<'a>> {
    let found = parse(name, rest)?;
    let mut paths = found.words.iter().chain(&found.values);
    let stays_out = names_repositories(name) || !paths.any(|path| leads_there(path));
    stays_out.then_some(found)
}

/// Only the options are looked at.
pub(crate) fn parse<'a>(name: &str, rest: &'a [String]) -> Option<Read<'a>> {
    let known = KNOWN.iter().find(|known| lists(known.names, name))?;
    if rest.len() > MOST_WORDS {
        return None;
    }
    let by_strategy = matches!(name, "merge" | "rebase");
    let mut found = Read::default();
    let mut words = rest.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if word == "--" {
            found.words.extend(words);
            break;
        }
        if word == "-" || !word.starts_with('-') {
            found.words.push(word);
            continue;
        }
        if word.starts_with("--") {
            let (option, value) = match word.split_once('=') {
                Some((option, value)) => (option, Some(value)),
                None => (word, None),
            };
            found.options.push(option);
            let value = match value {
                None if lists(known.plain, option) => continue,
                None if lists(known.valued, option) => words.next()?,
                Some(value) if lists(known.valued, option) || lists(known.optional, option) => {
                    value
                }
                _ => return None,
            };
            if option == "--strategy" && !STRATEGIES.contains(&value) {
                return None;
            }
            if !WRITTEN.contains(&option) {
                found.values.push(value);
            }
            continue;
        }
        for (at, letter) in word.char_indices().skip(1) {
            found.letters.push(letter);
            if known.letters.contains(letter) {
                continue;
            }
            if !known.with_value.contains(letter) {
                return None;
            }
            let value = match &word[at + letter.len_utf8()..] {
                "" => words.next()?,
                value => value,
            };
            if letter == 's' && by_strategy && !STRATEGIES.contains(&value) {
                return None;
            }
            if letter != 'm' {
                found.values.push(value);
            }
            break;
        }
    }
    Some(found)
}

/// Whether what Git wrote down about an unfinished rebase starts something as
/// soon as it goes on. `todo` is the list of steps, `strategy` a name.
pub fn goes_on_quietly(todo: &str, strategy: &str) -> bool {
    let starts = |line: &str| matches!(line.split_whitespace().next(), Some("exec" | "x"));
    let strategy = strategy.trim();
    !todo.lines().any(starts) && (strategy.is_empty() || STRATEGIES.contains(&strategy))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Option<Vec<String>> {
        let mut words = line.split_whitespace().map(str::to_owned);
        let name = words.next()?;
        let rest: Vec<String> = words.collect();
        let found = super::read(&name, &rest)?;
        Some(found.words.into_iter().map(str::to_owned).collect())
    }

    #[test]
    fn knows_what_agents_usually_write() {
        for line in [
            "add -A",
            "commit -am message",
            "commit --amend --no-edit",
            "commit -F -",
            "merge --no-ff -s ours topic",
            "rebase --onto main topic~3 topic",
            "rebase --continue",
            "cherry-pick -x abc",
            "revert --no-edit HEAD",
            "restore --staged -s HEAD~1 a.txt",
            "checkout -b topic origin/main",
            "switch -",
            "branch -Df topic",
            "tag -a v1 -m x",
            "stash push -um note",
            "fetch -p origin",
            "push -u origin HEAD",
            "push --force-with-lease=main:abc origin main",
            "apply -p1 a.patch",
            "commit -m .git/x",
            "mv a.git .gitignore",
        ] {
            assert!(read(line).is_some(), "{line}");
        }
        assert_eq!(read("push -u origin main").unwrap(), ["origin", "main"]);
        assert_eq!(read("push -- elsewhere").unwrap(), ["elsewhere"]);
    }

    #[test]
    fn does_not_try_what_starts_a_program_or_counts_for_real() {
        for line in [
            // Git carries these out, although only a rehearsal was asked for.
            "push --no-dry-run origin main",
            "fetch --no-dry-run",
            // They cut the history of the project off, also with `--dry-run`.
            "fetch --depth 1 origin",
            "fetch --deepen=1",
            "fetch --shallow-since=yesterday",
            "fetch --unshallow",
            "fetch -k origin",
            "fetch --upload-pack=evil origin",
            "fetch --upload-p evil origin",
            "push --receive-pack=evil origin",
            "push --exec=evil origin",
            "push --repo=evil",
            "rebase -xevil main",
            "rebase -qxevil main",
            "rebase --exe=evil main",
            "rebase -i main",
            "rebase -s evil main",
            "merge -sevil main",
            "merge --strategy=evil main",
            "cherry-pick --strategy evil abc",
            "commit -e",
            "commit -aS",
            "commit --template=x",
            "add -p",
            "tag -s v1",
            "apply --unsafe-paths a.patch",
            // Git keeps its own files there.
            "mv a.txt .git/x",
            "mv -- a.txt web/../.GIT/x",
            "rm --cached .git/x",
            "restore --pathspec-from-file=.git/x",
            "apply --directory .git a.patch",
            "commit -F .git/x",
            "checkout --recurse-submodules main",
            // These have no place on the list at all.
            "send-pack x",
            "config core.editor evil",
            "bundle create /tmp/x HEAD",
            "checkout-index --prefix=/tmp/ -a",
            "submodule update",
            "worktree add /tmp/x",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
    }

    #[test]
    fn what_stands_in_front_counts_as_well() {
        let can = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            can_be_tried(&words)
        };
        for line in [
            "switch topic",
            "-C sub --no-pager switch topic",
            "--git-dir=.git --work-tree . -P reset --hard",
            "--git-dir -c switch topic",
        ] {
            assert!(can(line), "{line}");
        }
        for line in [
            "-c x=y switch topic",
            "-C sub -c x=y switch topic",
            "--config-env=x=Y switch topic",
            "--exec-path=evil switch topic",
            // They decide which files a name stands for.
            "--icase-pathspecs clean -fdx .ENV",
            "--literal-pathspecs rm a.txt",
            "--attr-source x switch topic",
            "--no-replace-objects switch topic",
            "--bare reset --hard",
            "switch --new-option topic",
            "worktree remove --force x",
            "unknown",
            "",
        ] {
            assert!(!can(line), "{line}");
        }
    }

    #[test]
    fn a_trial_run_has_to_be_certain() {
        let dry = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            is_dry(&words[0], &words[1..])
        };
        for line in [
            "push --dry-run",
            "push -n origin main",
            "clean -nd",
            "add -n .",
            "fetch --dry-run",
        ] {
            assert!(dry(line), "{line}");
        }
        for line in [
            "push --dry-run --no-dry-run origin main",
            "push -o -n origin main",
            "clean -f -e -n",
            "clean -fe -n",
            "push -- -n",
            // Without tags, and without a commit.
            "fetch -n origin",
            "commit -n -m x",
            "push origin main",
        ] {
            assert!(!dry(line), "{line}");
        }
    }

    #[test]
    fn a_rebase_with_a_program_in_its_list_is_not_continued() {
        assert!(goes_on_quietly("pick abc x\nfixup def y\n", ""));
        assert!(goes_on_quietly("", "ort\n"));
        assert!(!goes_on_quietly("pick abc\n exec evil\n", ""));
        assert!(!goes_on_quietly("x evil", "") && !goes_on_quietly("", "evil"));
    }
}
