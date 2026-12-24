//! Parses `git blame --porcelain`: which commit a line comes from.

use std::collections::HashMap;

use serde::Serialize;

use crate::diff::display_text;
use crate::time::rfc3339_from_git;

/// Longer files would make the page slow.
pub const MAX_LINES: usize = 6000;

/// Lines next to each other that come from the same commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Block {
    /// `None` for lines that are not committed yet.
    pub commit: Option<String>,
    pub author: String,
    pub date: String,
    pub subject: String,
    /// Number of the first line, counted from one.
    pub first: usize,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Blame {
    pub blocks: Vec<Block>,
    /// The file goes on, but the rest is not shown.
    pub cut: bool,
}

#[derive(Default, Clone)]
struct Origin {
    author: String,
    date: String,
    subject: String,
}

pub fn parse_blame(output: &[u8]) -> Blame {
    // Git describes a commit only the first time it appears.
    let mut origins: HashMap<String, Origin> = HashMap::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut commit = String::new();
    let mut number = 0;
    for line in output.split(|byte| *byte == b'\n') {
        if let Some(content) = line.strip_prefix(b"\t") {
            if number > MAX_LINES {
                return Blame { blocks, cut: true };
            }
            let text = display_text(content);
            let id = (!commit.bytes().all(|byte| byte == b'0')).then(|| commit.clone());
            match blocks.last_mut() {
                Some(block) if block.commit == id => block.lines.push(text),
                _ => {
                    let origin = origins.get(&commit).cloned().unwrap_or_default();
                    blocks.push(Block {
                        commit: id,
                        author: origin.author,
                        date: origin.date,
                        subject: origin.subject,
                        first: number,
                        lines: vec![text],
                    });
                }
            }
            continue;
        }
        let text = String::from_utf8_lossy(line);
        let (key, value) = text.split_once(' ').unwrap_or((&text, ""));
        if key.len() >= 40 && key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            commit = key.to_owned();
            let position = value.split(' ').nth(1).and_then(|at| at.parse().ok());
            number = position.unwrap_or(number + 1);
            continue;
        }
        let origin = origins.entry(commit.clone()).or_default();
        match key {
            "author" => origin.author = value.to_owned(),
            "author-time" => origin.date = rfc3339_from_git(value),
            "summary" => origin.subject = value.to_owned(),
            _ => {}
        }
    }
    Blame { blocks, cut: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_lines_of_the_same_commit() {
        let a = "a".repeat(40);
        let none = "0".repeat(40);
        let output = format!(
            "{a} 1 1 2\nauthor Ann\nauthor-time 0\nsummary feat: x\nfilename f\n\tone\n{a} 2 2\n\ttwo\n\
             {none} 3 3 1\nauthor Not Committed Yet\nauthor-time 0\nsummary Version of f\n\tthree\n{a} 3 4 1\n\tfour\n"
        );
        let blame = parse_blame(output.as_bytes());
        let short: Vec<_> = blame
            .blocks
            .iter()
            .map(|block| (block.commit.is_some(), block.first, block.lines.len()))
            .collect();
        assert_eq!(short, [(true, 1, 2), (false, 3, 1), (true, 4, 1)]);
        assert_eq!(blame.blocks[2].subject, "feat: x");
        assert!(!blame.cut);
    }
}
