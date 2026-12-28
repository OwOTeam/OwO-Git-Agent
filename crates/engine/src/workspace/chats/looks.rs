//! What the model behind "Ask AI" can look up by itself. Everything here only
//! reads, leaves files with secrets out, and masks what looks like a token.

use owo_git_domain::model::RepoEntry;
use owo_git_domain::redact::is_sensitive_path;
use serde_json::Value;

use super::super::Workspace;
use super::super::lookups::{range, safe};
use super::super::tools::{Input, PATH, Tool, flag, number, text};
use crate::error::Result;
use crate::git::Git;

const MOST_NAMES: usize = 300;
const MOST_FILES: usize = 100_000;

/// In addition to `TOOLS`, which agents have as well.
pub const LOOKS: &[Tool] = &[
    Tool {
        name: "read_file",
        about: "Reads a file of the project, with line numbers. Without a range, the first 1000 lines.",
        arguments: &[
            text("path", PATH, true),
            number("first", "First line, counted from 1"),
            number("last", "Last line"),
        ],
    },
    Tool {
        name: "find_files",
        about: "Lists files whose path contains these words. Without words, all of them.",
        arguments: &[text(
            "words",
            "Part of the path; upper and lower case are the same",
            false,
        )],
    },
    Tool {
        name: "search_code",
        about: "Finds lines in the files of the project, as path:line:text.",
        arguments: &[
            text(
                "words",
                "Text to find; upper and lower case are the same",
                true,
            ),
            text("path", "Only in this folder or file", false),
            flag(
                "pattern",
                "The words are a POSIX extended regular expression",
            ),
        ],
    },
];

/// The argument that says most about a use, for the list below an answer.
pub fn about(input: &Value) -> String {
    let input = Input(input);
    let mut parts: Vec<String> = Vec::new();
    for name in [
        "words", "author", "since", "until", "path", "commit", "source", "job",
    ] {
        parts.extend(
            input
                .text(name)
                .map(|text| text.chars().take(200).collect()),
        );
    }
    if let (Some(first), Some(last)) = (input.whole("first"), input.whole("last")) {
        parts.push(format!("{first}–{last}"));
    }
    parts.join(" · ")
}

impl Workspace {
    pub(super) async fn look_closer(
        &self,
        repo: &RepoEntry,
        git: &Git,
        name: &str,
        input: &Value,
    ) -> Result<(String, Option<String>)> {
        let mut actual = None;
        let given = Input(input);
        let answer = match name {
            "read_file" => {
                let (first, last) = range(given);
                let part = git.excerpt(given.need("path")?, first, last).await?;
                let end = last.min(part.total);
                let mut shown = part.path.clone();
                if let (Some(first), Some(last)) = (given.whole("first"), given.whole("last")) {
                    shown.push_str(&format!(" · {first}–{last}"));
                }
                actual = Some(shown);
                format!(
                    "{}\nLines {first} to {end} of {}:\n{}",
                    part.path, part.total, part.text
                )
            }
            "find_files" => {
                let words = given.text("words").unwrap_or_default().to_lowercase();
                let (names, _) = git.files("", MOST_FILES).await?;
                let fits = |name: &String| {
                    name.to_lowercase().contains(&words) && !is_sensitive_path(name)
                };
                let found: Vec<String> = names.into_iter().filter(fits).collect();
                let shown = found.iter().take(MOST_NAMES).cloned().collect::<Vec<_>>();
                format!("{} files:\n{}", found.len(), shown.join("\n"))
            }
            "search_code" => {
                let (words, path) = (given.need("words")?, given.text("path"));
                let (found, more) = git.search(words, path, given.flag("pattern")).await?;
                let note = if more { "\n[more was found]" } else { "" };
                format!("{} lines:\n{}{note}", found.len(), found.join("\n"))
            }
            _ => {
                // These are short enough already, and say how much is missing.
                if let Some(found) = self.look_into_records(&repo.id, git, name, given).await {
                    return found.map(|text| (text, None));
                }
                self.look(repo, git, name, input).await?
            }
        };
        Ok((safe(&answer), actual))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn says_in_a_few_words_what_was_looked_up() {
        let input = json!({ "path": "src/a.rs", "first": "3", "last": 9, "other": "x" });
        assert_eq!(about(&input), "src/a.rs · 3–9");
        assert_eq!(about(&json!({ "words": "login", "path": "" })), "login");
        assert_eq!(about(&Value::Null), "");
    }
}
