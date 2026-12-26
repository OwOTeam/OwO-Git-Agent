//! What the words in a line mean to a shell.

pub(super) const BLANK: [char; 2] = [' ', '\t'];
pub(super) const SHELLS: [&str; 5] = ["bash", "dash", "ksh", "sh", "zsh"];
/// They run what follows, after some options of their own.
pub(super) const STARTERS: [&str; 17] = [
    "builtin",
    "caffeinate",
    "command",
    "doas",
    "env",
    "exec",
    "ionice",
    "nice",
    "nohup",
    "owo-git-agent",
    "setsid",
    "stdbuf",
    "sudo",
    "time",
    "timeout",
    "watch",
    "xargs",
];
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

/// The program without its folder.
pub(super) fn name_of(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or_default();
    name.strip_suffix(".exe").unwrap_or(name)
}
