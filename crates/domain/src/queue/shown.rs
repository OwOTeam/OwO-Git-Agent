//! A command as others may see it: secrets are dots, and it is not longer than
//! a line or two.

use crate::redact::{DOTS, hidden};
use crate::secrets::is_secret_name;

const MOST_CHARS: usize = 200;
/// Short options that hold a password, with or without a space behind them.
const SHORT: [(&str, &str); 6] = [
    ("mysql", "-p"),
    ("mysqldump", "-p"),
    ("mariadb", "-p"),
    ("sshpass", "-p"),
    ("docker", "-p"),
    ("redis-cli", "-a"),
];

/// The words of a command as one line. It is only for people: nobody could run
/// it again from this.
pub fn shown(words: &[String]) -> String {
    let mut line = String::new();
    let mut before = Before::Nothing;
    let mut short = None;
    for word in words {
        if !line.is_empty() {
            line.push(' ');
        }
        let program = word.rsplit(['/', '\\']).next();
        let holds = SHORT.iter().find(|(name, _)| program == Some(*name));
        short = holds.map(|(_, option)| *option).or(short);
        let is_option = word.starts_with('-');
        let attached = short.and_then(|option| Some((option, word.strip_prefix(option)?)));
        let part = match (before, attached) {
            (Before::Secret, _) if !is_option => DOTS.to_owned(),
            (Before::Account, _) if !is_option => account(word),
            (_, Some((option, value))) if !value.is_empty() => format!("{option}{DOTS}"),
            _ => plain(word),
        };
        before = match word.as_str() {
            "-u" | "--user" => Before::Account,
            _ if attached.is_some_and(|(_, value)| value.is_empty()) => Before::Secret,
            _ if is_option && !word.contains('=') && is_secret_name(word) => Before::Secret,
            _ => Before::Nothing,
        };
        line.push_str(&quoted(&part));
    }
    let line = hidden(&line);
    if line.chars().count() <= MOST_CHARS {
        return line;
    }
    let start: String = line.chars().take(MOST_CHARS - 1).collect();
    format!("{start}…")
}

/// What the option before a word says about it.
#[derive(Clone, Copy)]
enum Before {
    Nothing,
    /// `--token abc`
    Secret,
    /// `-u name:password`, as `curl` has it.
    Account,
}

fn account(word: &str) -> String {
    match word.split_once(':') {
        Some((name, password)) if !password.is_empty() => format!("{name}:{DOTS}"),
        _ => plain(word),
    }
}

/// `NAME=value` within one word.
fn plain(word: &str) -> String {
    if let Some((name, value)) = word.split_once('=')
        && !value.is_empty()
    {
        if is_secret_name(name) {
            return format!("{name}={DOTS}");
        }
        if name == "--user" {
            return format!("{name}={}", account(value));
        }
    }
    word.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn quoted(word: &str) -> String {
    let simple = |letter: char| !letter.is_whitespace() && !"'\"$`&|;<>()*?".contains(letter);
    if !word.is_empty() && word.chars().all(simple) {
        word.to_owned()
    } else {
        format!("'{word}'")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(words: &[&str]) -> String {
        shown(
            &words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn stays_as_it_was_typed() {
        assert_eq!(of(&["cargo", "test", "-p", "shop"]), "cargo test -p shop");
        assert_eq!(
            of(&["bash", "-c", "cd web &&\n  npm test"]),
            "bash -c 'cd web && npm test'"
        );
        assert_eq!(of(&["echo", ""]), "echo ''");
        assert_eq!(of(&["run", "-u", "1000:1000x"]), "run -u 1000:•••");
    }

    #[test]
    fn hides_secrets_in_every_place() {
        let key = format!("ghp_{}", "0123456789abcdefghij");
        for words in [
            vec!["deploy", "--token", "hunter2"],
            vec!["deploy", "--api-key=hunter2", "shop"],
            vec!["env", "DB_PASSWORD=hunter2", "cargo", "test"],
            vec!["psql", "postgres://shop:hunter2@db.example.com/shop"],
            vec!["bash", "-c", "export TOKEN=hunter2; npm test"],
            vec!["curl", "-u", "shop:hunter2", "https://example.com"],
            vec!["curl", "--user=shop:hunter2", "https://example.com"],
            vec!["mysql", "-phunter2", "shop"],
            vec!["/usr/bin/sshpass", "-p", "hunter2", "ssh", "shop"],
            vec!["curl", "-H", "Authorization: Bearer hunter2hunter2"],
        ] {
            let line = of(&words);
            assert!(!line.contains("hunter2"), "{line}");
            assert!(line.contains(DOTS), "{line}");
        }
        assert!(!of(&["run", &key]).contains("0123"));
    }

    #[test]
    fn a_secret_at_the_end_is_not_cut_in_half() {
        let long = "x".repeat(MOST_CHARS - 20);
        let line = of(&[&long, "--password=hunter2hunter2hunter2"]);
        assert!(!line.contains("hunter2") && line.chars().count() <= MOST_CHARS);
        let line = of(&["y".repeat(500).as_str()]);
        assert!(line.ends_with('…') && line.chars().count() == MOST_CHARS);
    }
}
