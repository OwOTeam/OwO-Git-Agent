//! Recognizes paths that lead into the folder where Git keeps its own files.
//! No command of an agent or a model has any business there.

use crate::trial;

/// macOS leaves these out when it compares names.
fn is_left_out(letter: char) -> bool {
    matches!(
        letter,
        '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{206a}'..='\u{206f}' | '\u{feff}'
    )
}

/// Whether some system takes this name for `.git`. The rules of all of them
/// count everywhere, because a project moves from one to another.
pub fn is_git_folder(name: &str) -> bool {
    let name: String = name
        .chars()
        .filter(|letter| !is_left_out(*letter))
        .collect();
    let name = name.trim_end_matches(['.', ' ']).to_lowercase();
    let short = name.strip_prefix("git~");
    name == ".git" || short.is_some_and(|rest| rest.parse::<u32>().is_ok())
}

/// Only looks at the words. A link can lead there as well.
pub fn leads_there(path: &str) -> bool {
    // `:` and `)` end what Git allows in front of a path, and on Windows `:`
    // begins a second name of the same file.
    path.split(['/', '\\', ':', ')']).any(is_git_folder)
}

/// Every word of a command that can be a path. Words of a message are not.
pub fn paths<'a>(name: &str, rest: &'a [String]) -> Vec<&'a str> {
    if let Some(read) = trial::parse(name, rest) {
        return [read.words, read.values].concat();
    }
    // Nobody knows its options, so each of them could have a path.
    let mut found = Vec::new();
    for word in rest {
        found.push(word.as_str());
        found.extend(word.split_once('=').map(|(_, value)| value));
        if word.starts_with('-') && !word.starts_with("--") {
            found.extend(word.get(2..));
        }
    }
    found
}

/// These name other repositories, which end in `.git` more often than not.
pub fn names_repositories(name: &str) -> bool {
    matches!(
        name,
        "clone" | "fetch" | "ls-remote" | "pull" | "push" | "remote" | "send-pack" | "submodule"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_folder_under_all_its_names() {
        for path in [
            ".git",
            ".git/",
            "./.git/x",
            "a/../.git/x",
            "/srv/shop/.git/x",
            "sub/.git",
            ".GIT/x",
            ".gIt\\x",
            "a\\.git\\x",
            "git~1/x",
            "GIT~12",
            ".git./x",
            ".git . /x",
            ".git::$INDEX_ALLOCATION/x",
            ".g\u{200c}it/x",
            "\u{feff}.git/x",
            ":(top).git/x",
            ":/.git",
        ] {
            assert!(leads_there(path), "{path}");
        }
        for path in [
            "",
            ".",
            "..",
            "...",
            "a.git",
            "a.git/b",
            ".github/x",
            ".gitignore",
            ".git-x",
            "git",
            "git~",
            "git~x",
            "x.git/config",
            "docs/git/x",
        ] {
            assert!(!leads_there(path), "{path}");
        }
    }

    #[test]
    fn finds_the_paths_in_a_command() {
        let of = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            let found = paths(&words[0], &words[1..]);
            found.into_iter().map(str::to_owned).collect::<Vec<_>>()
        };
        assert_eq!(of("mv -k a b"), ["a", "b"]);
        assert_eq!(of("commit -am .git"), Vec::<String>::new());
        assert_eq!(of("commit --author=.git -F x"), ["x"]);
        // Here, `-m` stands alone.
        assert_eq!(of("checkout -m .git"), [".git"]);
        assert_eq!(of("apply --directory=x a.patch"), ["a.patch", "x"]);
        // Not known, so everything counts.
        assert!(of("unknown -ox --to=y").contains(&"x".to_owned()));
        assert!(of("unknown -ox --to=y").contains(&"y".to_owned()));
    }
}
