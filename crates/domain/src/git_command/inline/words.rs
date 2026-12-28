//! What the words in a line mean to a shell.

use super::launches::executable;
use super::pieces::Word;
use crate::work::line::is_assignment;

pub(super) const BLANK: [char; 2] = [' ', '\t'];
pub(super) const SHELLS: [&str; 5] = ["bash", "dash", "ksh", "sh", "zsh"];
/// They get a line behind `-c`, like the shells.
pub(super) const LINE_TAKERS: [&str; 3] = ["runuser", "script", "su"];
/// They run what follows, after some options of their own.
pub(super) const STARTERS: [&str; 30] = [
    "busybox",
    "caffeinate",
    "chronic",
    "chrt",
    "dbus-run-session",
    "direnv",
    "doas",
    "env",
    "exec",
    "flock",
    "ionice",
    "mise",
    "nice",
    "nohup",
    "owo-git-agent",
    "parallel",
    "setsid",
    "ssh-agent",
    "start-process",
    "stdbuf",
    "strace",
    "sudo",
    "systemd-run",
    "taskset",
    "time",
    "timeout",
    "unbuffer",
    "watch",
    "wsl",
    "xargs",
];
/// The same, but what follows can also be a word of the shell, such as `cd`.
pub(super) const OWN_STARTERS: [&str; 4] = ["builtin", "command", "nocorrect", "noglob"];
/// Words of the shell in front of a command. Whether that runs depends on others.
pub(super) const RESERVED: [&str; 9] = [
    "!", "{", "do", "elif", "else", "if", "then", "until", "while",
];
/// Settings in front of a command that do not change what it does.
pub(super) const QUIET: [&str; 10] = [
    "EDITOR=true",
    "GIT_EDITOR=:",
    "GIT_EDITOR=true",
    "GIT_MERGE_AUTOEDIT=no",
    "GIT_PAGER=cat",
    "GIT_SEQUENCE_EDITOR=:",
    "GIT_SEQUENCE_EDITOR=true",
    "GIT_TERMINAL_PROMPT=0",
    "LC_ALL=C",
    "PAGER=cat",
];
/// Settings that lead Git, or `cd`, to another folder than the line says.
const MOVERS: [&str; 4] = ["CDPATH", "GIT_COMMON_DIR", "GIT_DIR", "GIT_WORK_TREE"];
/// They change settings for everything that follows.
pub(super) const SETTERS: [&str; 5] = ["declare", "export", "readonly", "set", "typeset"];
pub(super) const GOES: [&str; 4] = ["cd", "chdir", "set-location", "sl"];
pub(super) const GOES_FOR_NOW: [&str; 2] = ["push-location", "pushd"];
pub(super) const GOES_BACK: [&str; 2] = ["pop-location", "popd"];
/// Options in front of the folder that change nothing about where it is.
pub(super) const GOING: [&str; 7] = ["--", "-L", "-P", "-e", "-@", "-Path", "-LiteralPath"];
/// Behind these, `find` has a command.
pub(super) const FIND_RUNS: [&str; 4] = ["-exec", "-execdir", "-ok", "-okdir"];

/// The lines before the one that is only the mark, and what comes after it.
pub(super) fn up_to<'a>(text: &'a str, mark: &str, tabs: bool) -> Option<(&'a str, &'a str)> {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let end = at + line.len();
        let line = line.strip_suffix('\n').unwrap_or(line);
        let line = if tabs {
            line.trim_start_matches('\t')
        } else {
            line
        };
        if line == mark {
            return Some((&text[..at], &text[end..]));
        }
        at = end;
    }
    None
}

/// Whether the shell puts something else into a text without quotes.
pub(super) fn has_signs(text: &str) -> bool {
    text.contains(['$', '`', '\\'])
}

/// A letter that only means itself, behind what the word has so far.
pub(super) fn is_plain(letter: char, before: Option<&str>) -> bool {
    match letter {
        // At the beginning and after `=` and `:`, a folder stands for it.
        '~' => before.is_some_and(|word| word.ends_with(|last: char| last.is_ascii_alphanumeric())),
        // A program stands for `=x` at the beginning, in zsh.
        '=' => before.is_some(),
        _ => letter.is_alphanumeric() || "-_./:@^+,%".contains(letter),
    }
}

/// Both policies use the same search. For Git keep looking through unknown
/// wrapper arguments. For launches, an ordinary program like echo owns the
/// remaining arguments, even if they name another agent.
pub(super) fn start_after(wrapper: &str, rest: &[Word], reserve: bool) -> Option<usize> {
    let simple = matches!(
        wrapper,
        "env" | "nohup" | "exec" | "setsid" | "nice" | "time" | "sudo" | "timeout"
    );
    let mut value = false;
    let mut duration = wrapper == "timeout";
    rest.iter().position(|word| {
        if reserve && simple {
            if std::mem::take(&mut value) {
                return false;
            }
            let arg = word.text.as_str();
            if arg.starts_with('-') || is_assignment(arg) {
                value = match wrapper {
                    "env" => matches!(arg, "-u" | "--unset" | "-C" | "--chdir"),
                    "nice" => matches!(arg, "-n" | "--adjustment"),
                    "sudo" => matches!(arg, "-u" | "--user" | "-g" | "--group"),
                    "timeout" => matches!(arg, "-k" | "-s" | "--signal" | "--kill-after"),
                    "exec" => arg == "-a",
                    _ => false,
                };
                return false;
            }
            if std::mem::take(&mut duration) {
                return false;
            }
        }
        starts_something(word, reserve) || (reserve && simple)
    })
}

pub(super) fn starts_something(word: &Word, reserve: bool) -> bool {
    let name = name_of(&word.text);
    let more = ["cmd", "find", "git", "powershell", "pwsh"];
    more.contains(&name.as_str())
        || SHELLS.contains(&name.as_str())
        || (reserve && executable(&name).is_some())
}

/// The program without its folder. Some systems do not care about big letters.
pub(super) fn name_of(word: &str) -> String {
    let name = word.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.to_ascii_lowercase();
    match name.strip_suffix(".exe") {
        Some(name) => name.to_owned(),
        None => name,
    }
}

/// `GIT_DIR=x`, `GIT_DIR` after `export`, or `$env:GIT_DIR`.
pub(super) fn moves_git(word: &str) -> bool {
    let name = word.split('=').next().unwrap_or_default();
    let own = name
        .get(..5)
        .filter(|sign| sign.eq_ignore_ascii_case("$env:"));
    let name = own.map_or(name, |sign| &name[sign.len()..]);
    MOVERS.iter().any(|mover| mover.eq_ignore_ascii_case(name))
}

/// Whether `git` stands there the way a command does, and not as a part of
/// something else, such as `.git` or `github`.
pub(super) fn names_git(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.match_indices("git").any(|(at, name)| {
        let before = text[..at].chars().next_back();
        let behind = &text[at + name.len()..];
        let behind = behind.strip_prefix(".exe").unwrap_or(behind);
        let is_part = |c: char| c.is_alphanumeric() || "-_.$@".contains(c);
        !before.is_some_and(is_part)
            && (behind.is_empty()
                || behind.starts_with(|c: char| c.is_whitespace() || "'\"`\\;&|)}<>".contains(c)))
    })
}

/// Whether `HOME` is only read in a line, so that `~` stands for the same folder
/// from its beginning to its end.
pub(super) fn keeps_home(line: &str) -> bool {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    line.match_indices("HOME").all(|(at, name)| {
        let (before, behind) = (&line[..at], &line[at + name.len()..]);
        before.ends_with(['$', ':'])
            || before.ends_with("${")
            || before.ends_with(is_name)
            || behind.starts_with(is_name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_word_and_not_a_part_of_another() {
        for text in [
            "git push",
            "x;git",
            "'git' push",
            "/usr/bin/git push",
            "GIT.EXE push",
        ] {
            assert!(names_git(text), "{text}");
        }
        for text in [
            "",
            ".git/config",
            "github",
            "git-lfs",
            "my.git",
            "git@host:x",
            "legit x",
        ] {
            assert!(!names_git(text), "{text}");
        }
    }

    #[test]
    fn knows_what_changes_the_place() {
        for word in [
            "GIT_DIR=x",
            "GIT_WORK_TREE",
            "$env:GIT_DIR",
            "$Env:git_dir=x",
        ] {
            assert!(moves_git(word), "{word}");
        }
        assert!(!moves_git("GIT_EDITOR=x") && !moves_git("é$env:GIT_DIR"));
        for line in [
            "cd $HOME && cd ${HOME}/x",
            "JAVA_HOME=x HOMER=y",
            "$env:HOME",
        ] {
            assert!(keeps_home(line), "{line}");
        }
        for line in ["HOME=/x", "export HOME=/x; cd", "unset HOME", "read HOME"] {
            assert!(!keeps_home(line), "{line}");
        }
    }
}
