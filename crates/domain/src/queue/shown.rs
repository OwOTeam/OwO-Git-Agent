//! A command as others may see it: secrets are dots, and it is not longer than
//! a line or two.

use crate::redact::{DOTS, hidden};
use crate::secrets::is_secret_name;

const MOST_CHARS: usize = 200;
const MOST_OF_NAME: usize = 60;
/// Stands for what is not shown.
const LEFT_OUT: char = '…';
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
/// it again from this. `name` is what the user or an agent calls it.
///
/// Whole scripts are left out: what is in them can be anything, and no rule
/// finds every password in there.
pub fn shown(words: &[String], name: Option<&str>) -> String {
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
            (Before::Script, _) => LEFT_OUT.to_string(),
            (Before::Secret, _) if !is_option => DOTS.to_owned(),
            (Before::Account, _) if !is_option => account(word),
            (_, Some((option, value))) if !value.is_empty() => format!("{option}{DOTS}"),
            _ => plain(word),
        };
        before = match word.as_str() {
            _ if starts_script(word) => Before::Script,
            "-u" | "--user" => Before::Account,
            _ if attached.is_some_and(|(_, value)| value.is_empty()) => Before::Secret,
            _ if is_option && !word.contains('=') && is_secret_name(word) => Before::Secret,
            _ => Before::Nothing,
        };
        line.push_str(&part);
    }
    let line = cut(&hidden(&line), MOST_CHARS);
    let name = name.map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "));
    match name.filter(|name| !name.is_empty()) {
        Some(name) => format!("{}: {line}", cut(&hidden(&name), MOST_OF_NAME)),
        None => line,
    }
}

/// `bash -c`, also as `-lc`, `node -e`, `cmd /C`.
fn starts_script(word: &str) -> bool {
    let letters = word.strip_prefix('-').unwrap_or_default();
    let is_short = letters.chars().all(|letter| letter.is_ascii_alphabetic());
    matches!(
        word,
        "-e" | "--eval" | "--command" | "/C" | "/c" | "-Command"
    ) || is_short && letters.ends_with('c')
}

fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let start: String = text.chars().take(most - 1).collect();
    format!("{start}{LEFT_OUT}")
}

/// What the option before a word says about it.
#[derive(Clone, Copy)]
enum Before {
    Nothing,
    /// `-c 'cd web && npm test'`
    Script,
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

/// `NAME=value` within one word. More than one word in quotes, or anything that
/// means something to a shell, is a script or a text and not shown.
fn plain(word: &str) -> String {
    if word.is_empty() {
        return "''".to_owned();
    }
    let is_text = |letter: char| letter.is_whitespace() || "'\"$`&|;<>(){}".contains(letter);
    if let Some((name, value)) = word.split_once('=')
        && !value.is_empty()
        && !name.contains(is_text)
    {
        if is_secret_name(name) {
            return format!("{name}={DOTS}");
        }
        if name == "--user" {
            return format!("{name}={}", account(value));
        }
        if value.contains(is_text) {
            return format!("{name}={LEFT_OUT}");
        }
    }
    match word.contains(is_text) {
        true => LEFT_OUT.to_string(),
        false => word.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(words: &[&str]) -> String {
        named(words, None)
    }

    fn named(words: &[&str], name: Option<&str>) -> String {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        shown(&words, name)
    }

    #[test]
    fn stays_as_it_was_typed() {
        assert_eq!(of(&["cargo", "test", "-p", "shop"]), "cargo test -p shop");
        assert_eq!(of(&["echo", ""]), "echo ''");
        assert_eq!(of(&["run", "-u", "1000:1000x"]), "run -u 1000:•••");
    }

    /// No list of rules knows every program that takes a password.
    #[test]
    fn shows_nothing_of_a_script() {
        for words in [
            ["bash", "-c", "mysql -phunter2 shop"],
            [
                "bash",
                "-lc",
                concat!("curl -u ", "shop:hunter2 https://example.com"),
            ],
            ["sh", "-c", "hunter2"],
            ["python3", "-c", "login('hunter2')"],
            ["node", "-e", "hunter2()"],
            ["env", "RUN=login hunter2", "x"],
            ["psql", "host=db password=hunter2", "x"],
        ] {
            let line = of(&words);
            assert!(!line.contains("hunter2") && line.contains('…'), "{line}");
        }
        let words = ["bash", "-c", "cd web && npm test"];
        assert_eq!(of(&words), "bash -c …");
        let name = Some("tests of\n the web");
        assert_eq!(named(&words, name), "tests of the web: bash -c …");
        assert_eq!(named(&words, Some(" ")), "bash -c …");
        let line = named(&words, Some("deploy --token=hunter2hunter2"));
        assert!(!line.contains("hunter2"), "{line}");
        assert!(named(&words, Some(&"x".repeat(90))).starts_with(&"x".repeat(59)));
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
            assert!(line.contains(DOTS) || line.contains(LEFT_OUT), "{line}");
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
