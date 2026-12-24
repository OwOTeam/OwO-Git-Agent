//! What the options of a command say about it. Git also understands them cut
//! short, several letters together, and as the value of another one.

use super::lists::{
    APPLY_LOOKS, APPLY_READS, BRANCH_CHANGES, SETTING_CHANGES, SETTING_LOOKS, TAG_CHANGES,
};

/// Whether an option is there: in full, cut short as Git allows it, or as one
/// of several letters.
fn has_option(rest: &[String], letters: &str, long: &[&str]) -> bool {
    rest.iter().any(|word| match word.strip_prefix("--") {
        Some(option) => is_short_for(option, long),
        None => word
            .strip_prefix('-')
            .is_some_and(|word| word.chars().any(|letter| letters.contains(letter))),
    })
}

fn is_short_for(option: &str, long: &[&str]) -> bool {
    let option = option.split('=').next().unwrap_or_default();
    !option.is_empty() && long.iter().any(|known| known.starts_with(option))
}

/// Creates, renames or deletes one.
pub(super) fn changes_branches(rest: &[String]) -> bool {
    has_option(rest, "dDmMcCfu", &BRANCH_CHANGES)
}

pub(super) fn changes_tags(rest: &[String]) -> bool {
    has_option(rest, "dmFasuf", &TAG_CHANGES)
}

/// `--no-list` undoes `--list` in front of it. Whatever else is taken back, it
/// is not certain any more what the command does. `known` are options of their own.
pub(super) fn takes_back(rest: &[String], known: &[&str]) -> bool {
    let harmless = ["--no-color", "--no-column", "--no-abbrev"];
    let mut words = rest.iter().map(String::as_str);
    words.any(|word| {
        word.starts_with("--no-") && !known.contains(&word) && !harmless.contains(&word)
    })
}

/// `git apply` carries out a patch, unless it is told only to describe it. One
/// more option can change that again, so all of them have to be known.
pub(super) fn only_reads_patch(rest: &[String]) -> bool {
    let mut options = rest
        .iter()
        .map(String::as_str)
        .filter(|word| word.starts_with('-'));
    rest.first()
        .is_some_and(|word| APPLY_LOOKS.contains(&word.as_str()))
        && options.all(|word| APPLY_LOOKS.contains(&word) || APPLY_READS.contains(&word))
}

/// `symbolic-ref HEAD` only says where it points.
pub(super) fn shows_one_name(rest: &[String]) -> bool {
    let named = rest.iter().filter(|word| !word.starts_with('-')).count();
    named == 1 && !has_option(rest, "dm", &["delete"])
}

/// `config name` shows a setting, `config name value` writes it. Behind the
/// name, everything is a value, whatever it looks like.
pub(super) fn changes_settings(rest: &[String]) -> bool {
    let at = rest.iter().position(|word| !word.starts_with('-'));
    let (options, words) = rest.split_at(at.unwrap_or(rest.len()));
    let has = |list: &[&str]| options.iter().any(|word| list.contains(&word.as_str()));
    let first = words.first().map(String::as_str);
    if has_option(options, "e", &SETTING_CHANGES) {
        return true;
    }
    if has(&SETTING_LOOKS) || matches!(first, Some("get" | "list")) {
        return false;
    }
    let verbs = ["set", "unset", "edit", "rename-section", "remove-section"];
    first.is_some_and(|word| verbs.contains(&word)) || words.len() > 1
}

/// Whether a command that looks is told to write a file or to start a program.
/// Git understands options that are cut short.
pub(super) fn does_more(name: &str, rest: &[String]) -> bool {
    let options = rest.iter().take_while(|word| *word != "--");
    options.map(String::as_str).any(|word| {
        let short =
            |letter| !word.starts_with("--") && word.starts_with('-') && word.contains(letter);
        let long = |start: &str| word.starts_with(start);
        let output = word == "--output" || long("--output=");
        output
            || match name {
                "archive" => short('o') || long("--ou") || long("--ex"),
                "grep" => short('O') || long("--op"),
                "ls-remote" => long("--up") || long("--exe"),
                "interpret-trailers" => long("--in"),
                "format-patch" => long("--no-st"),
                _ => false,
            }
    }) || (name == "format-patch" && !rest.iter().any(|word| word == "--stdout"))
        || name == "difftool"
}
