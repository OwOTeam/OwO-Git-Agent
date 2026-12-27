//! Options in front of the command, such as `-C sub`.

use super::lists::WITH_VALUE;

/// They say where the command runs, and take a value.
const PLACES: [&str; 3] = ["-C", "--git-dir", "--work-tree"];
/// They change neither the result nor what is started.
const QUIET: [&str; 7] = [
    "-P",
    "-p",
    "--no-advice",
    "--no-lazy-fetch",
    "--no-optional-locks",
    "--no-pager",
    "--paginate",
];

pub(super) fn is_place(word: &str) -> bool {
    let option = word.split_once('=').map_or(word, |(option, _)| option);
    PLACES.contains(&option)
}

/// Only those that say where the command runs, in the order in which they came.
pub fn places(options: &[String]) -> Vec<&str> {
    let mut found = Vec::new();
    let mut words = options.iter().map(String::as_str);
    while let Some(word) = words.next() {
        let value = match WITH_VALUE.contains(&word) {
            true => words.next(),
            false => None,
        };
        if is_place(word) {
            found.push(word);
            found.extend(value);
        }
    }
    found
}

/// Whether they only say where the command runs. Others bring settings along, or
/// make names mean something else. A trial run does not have them, so it would
/// show another result.
pub fn brings_nothing(options: &[String]) -> bool {
    let mut words = options.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if PLACES.contains(&word) {
            words.next();
        } else if !is_place(word) && !QUIET.contains(&word) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_options_that_say_where() {
        let of = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            places(&words).join(" ")
        };
        assert_eq!(of("-C sub --no-pager -C .."), "-C sub -C ..");
        assert_eq!(
            of("--git-dir=a -c x=y --work-tree b"),
            "--git-dir=a --work-tree b"
        );
        // Values of others are not taken for them.
        assert_eq!(of("-c -C --namespace --git-dir=x -P"), "");
    }
}
