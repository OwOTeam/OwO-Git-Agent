//! What the model behind "Ask AI" can look up by itself. Everything here only
//! reads, leaves files with secrets out, and masks what looks like a token.

use owo_git_domain::model::RepoEntry;
use owo_git_domain::prompt::limit;
use owo_git_domain::redact::{Masked, is_sensitive_path};
use serde_json::{Value, json};

use super::super::Workspace;
use super::super::tools::{Argument, Kind, Tool};
use crate::error::{EngineError, Result};
use crate::git::{Git, LogQuery};

/// Characters of one answer. The model can ask for the rest.
pub const MOST_CHARS: usize = 40_000;
const MOST_LINES: usize = 1_000;
const MOST_NAMES: usize = 300;
const MOST_FILES: usize = 100_000;
const MOST_COMMITS: u32 = 50;

const fn text(name: &'static str, about: &'static str, needed: bool) -> Argument {
    Argument {
        name,
        about,
        kind: Kind::Text,
        needed,
    }
}

const fn number(name: &'static str, about: &'static str) -> Argument {
    Argument {
        name,
        about,
        kind: Kind::Number,
        needed: false,
    }
}

const PATH: &str = "Path from the top of the project, such as src/main.rs";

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
            Argument {
                name: "pattern",
                about: "The words are a POSIX extended regular expression",
                kind: Kind::Flag,
                needed: false,
            },
        ],
    },
    Tool {
        name: "commits",
        about: "Lists commits, latest first.",
        arguments: &[
            text("words", "In the message, the author or the id", false),
            text(
                "path",
                "Only commits that changed this file or folder",
                false,
            ),
            Argument {
                name: "all_branches",
                about: "Not only the current branch",
                kind: Kind::Flag,
                needed: false,
            },
        ],
    },
    Tool {
        name: "show_commit",
        about: "Shows a commit: message, files and what it changed.",
        arguments: &[
            text("commit", "Id, branch or tag", true),
            text("path", "Only the change in this file", false),
        ],
    },
    Tool {
        name: "line_history",
        about: "Shows which commit wrote each line of a part of a file.",
        arguments: &[
            text("path", PATH, true),
            number("first", "First line, counted from 1"),
            number("last", "Last line"),
        ],
    },
];

/// The argument that says most about a use, for the list below an answer.
pub fn about(input: &Value) -> String {
    let named = |name: &str| input[name].as_str().filter(|text| !text.is_empty());
    let mut parts: Vec<String> = Vec::new();
    for name in ["words", "path", "commit", "source", "job"] {
        parts.extend(named(name).map(|text| text.chars().take(200).collect()));
    }
    if let (Some(first), Some(last)) = (whole(input, "first"), whole(input, "last")) {
        parts.push(format!("{first}–{last}"));
    }
    parts.join(" · ")
}

/// Some models write numbers as text.
fn whole(input: &Value, name: &str) -> Option<usize> {
    let value = &input[name];
    let number = value.as_u64().map(|number| number as usize);
    number.or_else(|| value.as_str()?.parse().ok())
}

impl Workspace {
    pub(super) async fn look_closer(
        &self,
        repo: &RepoEntry,
        git: &Git,
        name: &str,
        input: &Value,
    ) -> Result<String> {
        let argument = |name: &str| input[name].as_str().filter(|text| !text.is_empty());
        let need = |name: &str| argument(name).ok_or_else(|| EngineError::new("bad_request", name));
        let (first, last) = (
            whole(input, "first").unwrap_or(1).max(1),
            whole(input, "last"),
        );
        let last = last.unwrap_or(usize::MAX).min(first + MOST_LINES - 1);
        let answer = match name {
            "read_file" => {
                let part = git.excerpt(need("path")?, first, last).await?;
                let end = last.min(part.total);
                format!("Lines {first} to {end} of {}:\n{}", part.total, part.text)
            }
            "find_files" => {
                let words = argument("words").unwrap_or_default().to_lowercase();
                let (names, _) = git.files("", MOST_FILES).await?;
                let fits = |name: &String| name.to_lowercase().contains(&words);
                let found: Vec<String> = names.into_iter().filter(fits).collect();
                let shown = found.iter().take(MOST_NAMES).cloned().collect::<Vec<_>>();
                format!("{} files:\n{}", found.len(), shown.join("\n"))
            }
            "search_code" => {
                let pattern = input["pattern"] == true;
                let (found, more) = git
                    .search(need("words")?, argument("path"), pattern)
                    .await?;
                let note = if more { "\n[more was found]" } else { "" };
                format!("{} lines:\n{}{note}", found.len(), found.join("\n"))
            }
            "commits" => {
                let query = LogQuery {
                    all: input["all_branches"] == true,
                    search: argument("words").map(str::to_owned),
                    path: argument("path").map(str::to_owned),
                    limit: MOST_COMMITS,
                };
                super::super::assistant::lines(&git.log(&query).await?).join("\n")
            }
            "show_commit" => {
                self.show_commit(git, need("commit")?, argument("path"))
                    .await?
            }
            "line_history" => {
                let blame = git.blame(need("path")?, None).await?;
                if is_sensitive_path(need("path")?) {
                    return Err(EngineError::code("ai_sensitive_file"));
                }
                let mut lines = Vec::new();
                for block in blame.blocks {
                    let commit = block.commit.unwrap_or_else(|| "uncommitted".to_owned());
                    let commit: String = commit.chars().take(9).collect();
                    for (at, line) in block.lines.iter().enumerate() {
                        let number = block.first + at;
                        if (first..=last).contains(&number) {
                            let (author, date) = (&block.author, &block.date);
                            let from = format!("{commit} {author} {date} {}", block.subject);
                            lines.push(format!("{number}\t{line}\t[{from}]"));
                        }
                    }
                }
                lines.join("\n")
            }
            _ => self.look(repo, git, name, input).await?,
        };
        Ok(limit(&Masked::default().mask(&answer), MOST_CHARS).0)
    }

    async fn show_commit(&self, git: &Git, id: &str, path: Option<&str>) -> Result<String> {
        let detail = git.commit_detail(id).await?;
        let files = detail.files.iter();
        let (hidden, shown): (Vec<_>, Vec<_>) = files
            .filter(|file| path.is_none_or(|path| file.path == path))
            .map(|file| file.path.clone())
            .partition(|path| is_sensitive_path(path));
        let facts = json!({
            "id": detail.commit.id, "author": detail.commit.author, "date": detail.commit.date,
            "message": detail.message, "files": detail.files, "not_shown": hidden,
        });
        let facts = serde_json::to_string_pretty(&facts).unwrap_or_default();
        let changes = git.commit_text(id, &shown).await?;
        Ok(format!("{facts}\n{changes}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_in_a_few_words_what_was_looked_up() {
        let input = json!({ "path": "src/a.rs", "first": "3", "last": 9, "other": "x" });
        assert_eq!(about(&input), "src/a.rs · 3–9");
        assert_eq!(about(&json!({ "words": "login", "path": "" })), "login");
        assert_eq!(about(&Value::Null), "");
    }
}
