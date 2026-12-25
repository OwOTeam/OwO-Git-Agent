//! Which branches a command takes to another commit or away. This decides what
//! is saved before an agent goes on, so in doubt a branch is one of them.

use super::Operation;
use crate::trial;

/// Whether a local branch that is not checked out moves or goes.
pub fn moves(operation: Operation, name: &str, rest: &[String], branch: &str) -> bool {
    let mut words = rest.iter().map(String::as_str);
    match operation {
        // The commands in which branches are what it is about.
        Operation::Branch | Operation::Other => words.any(|word| names(word, branch)),
        Operation::Fetch | Operation::Pull => words.any(|word| {
            let to = word.split_once(':').map(|(_, to)| to);
            to.is_some_and(|to| fits(to, branch))
        }),
        Operation::Switch => created(rest).is_some_and(|created| created == branch),
        // `git rebase main topic` goes to `topic` first.
        Operation::Rebase => {
            let words = plain_words(name, rest);
            words.len() > 1 && words.last().is_some_and(|word| fits(word, branch))
        }
        _ => false,
    }
}

/// Whether a push replaces or deletes this branch of the server. `None` if the
/// command does not say which ones, and only the settings know.
pub fn replaces(rest: &[String], current: Option<&str>, branch: &str) -> Option<bool> {
    let words = plain_words("push", rest);
    // The first one is the server.
    let targets = words.get(1..).filter(|targets| !targets.is_empty())?;
    Some(targets.iter().any(|word| {
        let word = word.trim_start_matches('+');
        let to = word.split_once(':').map_or(word, |(_, to)| to);
        // `:` alone stands for all that are there and here.
        match to {
            "" => true,
            "HEAD" | "@" => current == Some(branch),
            to => fits(to, branch),
        }
    }))
}

/// The server that a push names.
pub fn pushes_to(rest: &[String]) -> Option<&str> {
    plain_words("push", rest).first().copied()
}

/// Whether a push is about all branches, without naming them.
pub fn pushes_all(rest: &[String]) -> bool {
    const ALL: [&str; 4] = ["--all", "--branches", "--mirror", "--prune"];
    rest.iter().any(|word| {
        // Git takes the beginning of an option for all of it.
        word.len() > 3 && ALL.iter().any(|all| all.starts_with(word.as_str()))
    })
}

/// Without options and their values, where that is certain.
fn plain_words<'a>(name: &str, rest: &'a [String]) -> Vec<&'a str> {
    trial::read(name, rest).map_or_else(
        || {
            let words = rest.iter().map(String::as_str);
            words.filter(|word| !word.starts_with('-')).collect()
        },
        |read| read.words,
    )
}

/// The branch that `checkout -B` or `switch -C` begins anew.
fn created(rest: &[String]) -> Option<&str> {
    let mut words = rest.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if let Some(long) = word.strip_prefix("--") {
            let (option, value) = match long.split_once('=') {
                Some((option, value)) => (option, Some(value)),
                None => (long, None),
            };
            if option.starts_with("force-") && "force-create".starts_with(option) {
                return value.or_else(|| words.next());
            }
        } else if let Some(letters) = word.strip_prefix('-')
            && let Some(at) = letters.find(['B', 'C'])
        {
            let value = &letters[at + 1..];
            return if value.is_empty() {
                words.next()
            } else {
                Some(value)
            };
        }
    }
    None
}

/// Whether any part of a word can mean this branch, as in `-Dtopic`,
/// `--to=topic` or `main:refs/heads/topic`.
fn names(word: &str, branch: &str) -> bool {
    let value = word.split_once('=').map_or(word, |(_, value)| value);
    let short = word.starts_with('-') && !word.starts_with("--") && word.ends_with(branch);
    short || value.split(':').any(|part| fits(part, branch))
}

/// `refs/heads/*` means every branch.
fn fits(place: &str, branch: &str) -> bool {
    let place = place.trim_start_matches('+');
    let place = place.strip_prefix("refs/").unwrap_or(place);
    let place = place.strip_prefix("heads/").unwrap_or(place);
    match place.split_once('*') {
        Some((start, end)) => {
            branch.len() >= start.len() + end.len()
                && branch.starts_with(start)
                && branch.ends_with(end)
        }
        None => place == branch,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Effect, Parts, effect, parts};
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    /// The branches out of `main` and `topic` that move.
    fn moved(line: &str) -> Vec<&'static str> {
        let args = words(line);
        let Parts { name, rest, .. } = parts(&args).unwrap();
        let Effect::Does(operation) = effect(&args) else {
            panic!("{line} does nothing");
        };
        let all = ["main", "topic"].into_iter();
        all.filter(|branch| moves(operation, name, rest, branch))
            .collect()
    }

    #[test]
    fn finds_the_branch_that_moves() {
        for line in [
            "checkout -B topic main",
            "checkout -qBtopic main",
            "switch -C topic",
            "switch --force-create=topic main",
            "switch --force-c topic main",
            "fetch origin +main:topic",
            "fetch origin main:refs/heads/topic",
            "pull origin +main:topic",
            "rebase main topic",
            "rebase --onto main main~1 topic",
            "branch -D topic",
            "branch -f topic HEAD~1",
            "update-ref refs/heads/topic HEAD~1",
            "worktree add -B topic ../other",
        ] {
            assert_eq!(moved(line), ["topic"], "{line}");
        }
        assert_eq!(
            moved("fetch origin +refs/heads/*:refs/heads/*"),
            ["main", "topic"]
        );
    }

    #[test]
    fn going_somewhere_moves_nothing() {
        for line in [
            "switch topic",
            "checkout -b new topic",
            "switch -c new topic",
            "fetch origin topic",
            "fetch origin +topic:refs/remotes/origin/topic",
            "pull origin topic",
            "rebase topic",
            "merge topic",
            "reset --hard topic",
        ] {
            assert_eq!(moved(line), [""; 0], "{line}");
        }
    }

    #[test]
    fn finds_what_a_push_replaces() {
        let replaced = |line: &str| {
            let args = words(line);
            replaces(&args[1..], Some("topic"), "topic")
        };
        for line in [
            "push -f origin topic",
            "push -f origin HEAD",
            "push -f origin @",
            "push origin +HEAD",
            "push origin +main:topic",
            "push origin +HEAD:refs/heads/topic",
            "push origin :topic",
            "push -d origin topic",
            "push -f origin :",
            "push origin +refs/heads/*:refs/heads/*",
            "push -f -o ci.skip origin main topic",
        ] {
            assert_eq!(replaced(line), Some(true), "{line}");
        }
        for line in ["push -f origin main", "push -f origin HEAD:main"] {
            assert_eq!(replaced(line), Some(false), "{line}");
        }
        for line in ["push -f", "push -f origin", "push -f -o ci.skip origin"] {
            assert_eq!(replaced(line), None, "{line}");
        }
        assert!(pushes_all(&words("--mirror origin")) && pushes_all(&words("-f --al origin")));
        assert!(!pushes_all(&words("-f --atomic origin topic")));
    }
}
