//! What can be read from workflows of GitHub Actions and from their logs.

use serde::Serialize;

/// Whether a workflow file allows starting it by hand. A full parser for YAML
/// would be a large dependency for one word.
pub fn starts_by_hand(text: &str) -> bool {
    text.lines().any(|line| {
        // A comment, or the name inside of a condition, does not count.
        let line = line.split(" #").next().unwrap_or_default().trim();
        if line.starts_with('#') || line.contains("github.event") {
            return false;
        }
        let words = line.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        let named = words.clone().any(|word| word == "workflow_dispatch");
        let first = words.clone().find(|word| !word.is_empty());
        named && matches!(first, Some("workflow_dispatch" | "on"))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Text,
    /// The heading of a step.
    Group,
    Command,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogLine {
    pub kind: LogKind,
    pub text: String,
}

/// MATCHED: marks that GitHub writes into logs.
const MARKS: &[(&str, LogKind)] = &[
    ("##[group]", LogKind::Group),
    ("##[command]", LogKind::Command),
    ("[command]", LogKind::Command),
    ("##[warning]", LogKind::Warning),
    ("##[error]", LogKind::Error),
];

/// Lines without the time and without codes for colours.
pub fn read_log(text: &str) -> Vec<LogLine> {
    let lines = text.trim_start_matches('\u{feff}').lines();
    lines
        .map(|line| without_colours(without_time(line)))
        .filter(|line| line != "##[endgroup]")
        .map(|line| {
            let mark = MARKS.iter().find(|(mark, _)| line.starts_with(mark));
            match mark {
                Some((mark, kind)) => LogLine {
                    kind: *kind,
                    text: line[mark.len()..].to_owned(),
                },
                None => LogLine {
                    kind: LogKind::Text,
                    text: line,
                },
            }
        })
        .collect()
}

/// `2026-12-24T07:00:00.0000000Z text`
fn without_time(line: &str) -> &str {
    match line.split_once(' ') {
        Some((time, rest)) if is_time(time) => rest,
        None if is_time(line) => "",
        _ => line,
    }
}

fn is_time(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() > 20
        && bytes.len() < 40
        && bytes.ends_with(b"Z")
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[10] == b'T'
}

/// Removes sequences such as `ESC [ 3 1 m`.
fn without_colours(line: &str) -> String {
    let mut clean = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            clean.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            // The sequence ends with a letter.
            for c in chars.by_ref() {
                if ('@'..='~').contains(&c) {
                    break;
                }
            }
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_workflows_that_start_by_hand() {
        for yes in [
            "on:\n  push:\n  workflow_dispatch:\n",
            "on: [push, workflow_dispatch]\n",
            "on: workflow_dispatch",
            "on:\n  - workflow_dispatch",
            "\"on\":\n  workflow_dispatch: # by hand\n    inputs:\n",
        ] {
            assert!(starts_by_hand(yes), "{yes}");
        }
        for no in [
            "on:\n  push:\n",
            "# workflow_dispatch:\non: push",
            "on: push # not workflow_dispatch",
            "    if: github.event_name == 'workflow_dispatch'",
            "    name: explains workflow_dispatch",
        ] {
            assert!(!starts_by_hand(no), "{no}");
        }
    }

    #[test]
    fn cleans_a_log() {
        let text = "\u{feff}2026-12-24T07:00:00.0000000Z ##[group]Run tests\n\
            2026-12-24T07:00:01.0000000Z \u{1b}[36;1mcargo test\u{1b}[0m\n\
            2026-12-24T07:00:01.0000000Z ##[endgroup]\n\
            2026-12-24T07:00:02.0000000Z\n\
            ##[error]Process completed with exit code 1.\nplain Z line";
        let lines = read_log(text);
        let found: Vec<_> = lines
            .iter()
            .map(|line| (line.kind, line.text.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                (LogKind::Group, "Run tests"),
                (LogKind::Text, "cargo test"),
                (LogKind::Text, ""),
                (LogKind::Error, "Process completed with exit code 1."),
                (LogKind::Text, "plain Z line"),
            ]
        );
    }
}
