//! AI features. Each one gathers facts, removes secrets, asks, and checks the
//! reply. None of them changes a repository: the user applies the result.

use owo_git_domain::conflict::blocks;
use owo_git_domain::history::Commit;
use owo_git_domain::model::Language;
use owo_git_domain::prompt::{
    self, ConflictContext, ConflictSuggestion, MAX_CONTEXT_CHARS, Prompt, conflict_suggestion,
    limit,
};
use owo_git_domain::redact::{Masked, is_sensitive_path};
use owo_git_domain::status::{ChangeKind, Status};
use serde_json::json;

use super::Workspace;
use crate::ai::{Effort, Message, ProgressSender, Request, Speaker, ask, reply};
use crate::error::{EngineError, Result};
use crate::git::{Git, LogQuery, OperationKind, Side, SideRole};

const LISTED_FILES: usize = 400;
const MAX_README_CHARS: usize = 6_000;

impl Workspace {
    pub async fn write_commit_message(
        &self,
        id: &str,
        language: Language,
        progress: &ProgressSender,
    ) -> Result<String> {
        let repo = self.repo(id)?;
        let model = self.model_for(&repo).await?;
        let git = Git::new(&repo.path);
        let staged = git.status().await?.staged;
        if staged.is_empty() {
            return Err(EngineError::code("nothing_staged"));
        }
        let paths = staged.into_iter().map(|change| change.path).collect();
        let diff = safe_changes(&git, paths, true, &mut Masked::default()).await?;
        let recent = git
            .log(&LogQuery {
                limit: 12,
                ..LogQuery::default()
            })
            .await?;
        let subjects: Vec<String> = recent.into_iter().map(|commit| commit.subject).collect();
        let prompt = prompt::commit_message(language, &diff, &subjects);
        let reply = ask(&model, &request(prompt, Effort::Low), progress).await?;
        Ok(without_fence(&reply))
    }

    /// Proposes a text for every conflict of a file. Nothing is written.
    pub async fn suggest_resolution(
        &self,
        id: &str,
        path: &str,
        language: Language,
        progress: &ProgressSender,
    ) -> Result<ConflictSuggestion> {
        let repo = self.repo(id)?;
        if is_sensitive_path(path) {
            return Err(EngineError::new("ai_sensitive_file", path));
        }
        let model = self.model_for(&repo).await?;
        let git = Git::new(&repo.path);
        let file = git.conflict_file(path).await?;
        let original: Vec<_> = blocks(&file.segments).cloned().collect();
        if original.is_empty() {
            return Err(EngineError::new("not_text", path));
        }

        let mut masked = Masked::default();
        let mut safe = original.clone();
        for block in &mut safe {
            block.ours = masked.mask(&block.ours);
            block.theirs = masked.mask(&block.theirs);
            block.base = block.base.as_deref().map(|base| masked.mask(base));
        }
        let text = tokio::fs::read_to_string(git.path().join(path)).await?;
        let (text, _) = limit(&masked.mask(&text), MAX_CONTEXT_CHARS);
        let overview = git.conflicts().await?;
        let (ours, theirs) = git.conflict_commits(path).await?;
        let context = ConflictContext {
            path,
            operation: operation_name(overview.operation.map(|operation| operation.kind)),
            ours_is: &describe(&overview.ours),
            theirs_is: &describe(&overview.theirs),
            ours_commits: &lines(&ours),
            theirs_commits: &lines(&theirs),
            file: &text,
        };
        let prompt = prompt::conflict(language, &context, &safe);
        let reply = ask(&model, &request(prompt, Effort::High), progress).await?;
        // Checked against the original blocks, so side texts keep their secrets.
        let reply = reply::read_conflicts(&reply)?;
        Ok(conflict_suggestion(reply, &original, &masked))
    }

    pub async fn explain_integration(
        &self,
        id: &str,
        source: &str,
        language: Language,
        progress: &ProgressSender,
    ) -> Result<String> {
        let repo = self.repo(id)?;
        let model = self.model_for(&repo).await?;
        let preview = Git::new(&repo.path).preview(source).await?;
        let facts = json!({
            "current_branch": preview.branch,
            "source": preview.source,
            "recommended": preview.advice.strategy,
            "main_reason": preview.advice.reason,
            "local_commits": preview.ahead,
            "incoming_commits": preview.behind,
            "local_commits_already_on_a_remote": preview.published,
            "files_in_conflict_when_merging": preview.merge_conflicts,
            "first_conflict_when_rebasing": preview.rebase_stop,
            "commits_a_rebase_would_rewrite": preview.rebase_steps,
            "files_changed_on_both_sides": preview.changed_on_both,
        });
        let facts = serde_json::to_string_pretty(&facts).unwrap_or_default();
        let mut masked = Masked::default();
        let incoming = lines(&preview.incoming);
        let local = lines(&preview.local);
        let prompt = prompt::explain_strategy(language, &masked.mask(&facts), &incoming, &local);
        ask(&model, &request(prompt, Effort::Low), progress).await
    }

    /// Answers a question about the project from a fresh snapshot.
    pub async fn chat(
        &self,
        id: &str,
        messages: Vec<Message>,
        language: Language,
        progress: &ProgressSender,
    ) -> Result<String> {
        let ends_with_question = messages
            .last()
            .is_some_and(|message| message.speaker == Speaker::User && !message.text.is_empty());
        if !ends_with_question {
            return Err(EngineError::code("bad_request"));
        }
        let repo = self.repo(id)?;
        let model = self.model_for(&repo).await?;
        let snapshot = snapshot(&Git::new(&repo.path)).await?;
        let request = Request {
            system: prompt::assistant(language, &repo.name, &snapshot),
            messages,
            schema: None,
            effort: Effort::Medium,
        };
        ask(&model, &request, progress).await
    }
}

fn request(prompt: Prompt, effort: Effort) -> Request {
    Request {
        system: prompt.system,
        messages: vec![Message {
            speaker: Speaker::User,
            text: prompt.user,
        }],
        schema: reply::schema(prompt.reply),
        effort,
    }
}

/// Changes as text, without files that hold secrets and without tokens.
async fn safe_changes(
    git: &Git,
    paths: Vec<String>,
    staged: bool,
    masked: &mut Masked,
) -> Result<String> {
    let (hidden, visible): (Vec<_>, Vec<_>) =
        paths.into_iter().partition(|path| is_sensitive_path(path));
    let diff = git.changes_text(&visible, staged).await?;
    let (mut text, _) = limit(&masked.mask(&diff), MAX_CONTEXT_CHARS);
    for path in hidden {
        text.push_str(&format!("[changed, content withheld: {path}]\n"));
    }
    Ok(text)
}

async fn snapshot(git: &Git) -> Result<String> {
    let mut masked = Masked::default();
    let status = git.status().await?;
    let operation = git.operation().await?;
    let recent = git
        .log(&LogQuery {
            limit: 30,
            ..LogQuery::default()
        })
        .await?;
    let branches: Vec<String> = git
        .branches()
        .await?
        .into_iter()
        .take(40)
        .map(|branch| {
            format!(
                "{} (ahead {}, behind {}, last commit {})",
                branch.name, branch.ahead, branch.behind, branch.date
            )
        })
        .collect();
    let mut text = describe_status(&status);
    if let Some(operation) = operation {
        let name = operation_name(Some(operation.kind));
        text.push_str(&format!(
            "A {name} is in progress and waits for the user.\n"
        ));
    }
    text.push_str(&format!(
        "\nRecent commits:\n{}\n",
        lines(&recent).join("\n")
    ));
    text.push_str(&format!("\nBranches:\n{}\n", branches.join("\n")));
    let files = git.tracked_files(LISTED_FILES).await?;
    text.push_str(&format!(
        "\nTracked files (first {LISTED_FILES}):\n{}\n",
        files.join("\n")
    ));
    if let Some(name) = files.iter().find(|name| name.to_lowercase() == "readme.md")
        && let Ok(readme) = tokio::fs::read_to_string(git.path().join(name)).await
    {
        let (readme, _) = limit(&masked.mask(&readme), MAX_README_CHARS);
        text.push_str(&format!("\n{name}:\n{readme}\n"));
    }
    if status.head.is_some() {
        let changed = status.staged.iter().chain(&status.unstaged);
        let mut paths: Vec<String> = changed
            .filter(|change| change.kind != ChangeKind::Untracked)
            .map(|change| change.path.clone())
            .collect();
        paths.sort();
        paths.dedup();
        let changes = safe_changes(git, paths, false, &mut masked).await?;
        text.push_str(&format!("\nUncommitted changes:\n{changes}"));
    }
    Ok(text)
}

fn describe_status(status: &Status) -> String {
    let names = |changes: &[owo_git_domain::status::FileChange]| {
        let names: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        }
    };
    format!(
        "Branch: {}\nUpstream: {} (ahead {}, behind {})\nStaged: {}\nNot staged: {}\nConflicts: {}\n",
        status.branch.as_deref().unwrap_or("none, HEAD is detached"),
        status.upstream.as_deref().unwrap_or("none"),
        status.ahead,
        status.behind,
        names(&status.staged),
        names(&status.unstaged),
        status.conflicts.len(),
    )
}

fn lines(commits: &[Commit]) -> Vec<String> {
    commits
        .iter()
        .map(|commit| {
            let id: String = commit.id.chars().take(9).collect();
            format!(
                "{id} {} ({}, {})",
                commit.subject, commit.author, commit.date
            )
        })
        .collect()
}

fn operation_name(kind: Option<OperationKind>) -> &'static str {
    match kind {
        Some(OperationKind::Merge) => "merge",
        Some(OperationKind::Rebase) => "rebase",
        Some(OperationKind::CherryPick) => "cherry-pick",
        Some(OperationKind::Revert) => "revert",
        None => "stash",
    }
}

fn describe(side: &Side) -> String {
    let role = match side.role {
        SideRole::CurrentBranch => "the branch the developer is on",
        SideRole::IncomingBranch => "the branch being merged in",
        SideRole::RebaseTarget => "the branch the commits are moved onto",
        SideRole::MovedCommit => "the developer's own commit that is being moved",
        SideRole::PickedCommit => "the commit being picked",
        SideRole::BeforeReverted => "the state before the commit being reverted",
        SideRole::StashedChanges => "changes that were stashed",
    };
    let name = side.name.as_deref().unwrap_or_default();
    let subject = side.commit.as_ref().map_or("", |commit| &commit.subject);
    format!("{role} {name} ({subject})")
}

/// Some models put the message into a code fence although told not to.
fn without_fence(reply: &str) -> String {
    let text = reply.trim();
    let inner = text
        .strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
        .and_then(|rest| rest.split_once('\n'))
        .map(|(_, body)| body.trim());
    inner.unwrap_or(text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::without_fence;

    #[test]
    fn removes_a_code_fence() {
        assert_eq!(
            without_fence("```text\nfix: x\n\nbody\n```\n"),
            "fix: x\n\nbody"
        );
        assert_eq!(without_fence(" fix: x \n"), "fix: x");
    }
}
