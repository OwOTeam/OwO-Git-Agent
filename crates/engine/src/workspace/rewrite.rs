//! Lets a model change lines the user has selected. Nothing is written: the
//! editor shows the difference, and the user takes it over or not.

use owo_git_domain::diff::FileDiff;
use owo_git_domain::redact::{Masked, is_sensitive_path};
use owo_git_domain::rewriting::{self, Around};
use owo_git_domain::usage::Feature;
use serde::{Deserialize, Serialize};

use super::Workspace;
use crate::ai::{Effort, ProgressSender};
use crate::error::{EngineError, Result};
use crate::git::compare_texts;

const MOST_CHARS: usize = 60_000;
/// Enough to see what the lines belong to.
const AROUND: usize = 20_000;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rewriting {
    pub path: String,
    /// The text in the editor, which may not be saved yet, in three parts.
    pub before: String,
    pub text: String,
    pub after: String,
    /// What should change.
    pub wish: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rewritten {
    /// In place of `text`.
    pub text: String,
    pub diff: FileDiff,
}

impl Workspace {
    pub async fn rewrite(
        &self,
        id: &str,
        wanted: Rewriting,
        progress: &ProgressSender,
    ) -> Result<Rewritten> {
        let repo = self.repo(id)?;
        let Rewriting {
            path,
            before,
            text,
            after,
            wish,
        } = wanted;
        if wish.trim().is_empty() || text.is_empty() {
            return Err(EngineError::code("bad_request"));
        }
        if is_sensitive_path(&path) {
            return Err(EngineError::new("ai_sensitive_file", path));
        }
        if text.chars().count() > MOST_CHARS {
            return Err(EngineError::code("ai_too_long"));
        }
        let model = self.model_for(&repo).await?;
        let mut masked = Masked::default();
        let around = Around {
            path: &path,
            before: &masked.mask(end_of(&before)),
            text: &masked.mask(&text),
            after: &masked.mask(start_of(&after)),
        };
        let prompt = rewriting::rewrite(&around, wish.trim());
        let request = super::assistant::request(prompt, Effort::Medium);
        let reply = self.ask(&model, &request, progress, id, Feature::Rewrite);
        let new = rewriting::rewritten(&reply.await?.text, &text);
        let new = masked.restore(&new);
        let old = format!("{before}{text}{after}");
        let diff = compare_texts(&path, &old, &format!("{before}{new}{after}")).await?;
        Ok(Rewritten { text: new, diff })
    }
}

fn end_of(text: &str) -> &str {
    let skip = text.chars().count().saturating_sub(AROUND);
    let at = text.char_indices().nth(skip).map_or(0, |(at, _)| at);
    // A half line would only confuse.
    match text[at..].find('\n') {
        Some(end) if at > 0 => &text[at + end + 1..],
        _ => &text[at..],
    }
}

fn start_of(text: &str) -> &str {
    let Some((at, _)) = text.char_indices().nth(AROUND) else {
        return text;
    };
    &text[..text[..at].rfind('\n').map_or(at, |end| end + 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_whole_lines_around_the_selection() {
        let long = "eine Zeile ä\n".repeat(4_000);
        assert!(end_of(&long).starts_with("eine") && end_of(&long).len() < long.len());
        assert!(start_of(&long).ends_with("ä\n") && start_of(&long).len() < long.len());
        assert_eq!((end_of("a\nb"), start_of("a\nb")), ("a\nb", "a\nb"));
    }
}
