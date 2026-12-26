//! Plans and to-do lists in the files of a project, for its board. They are only
//! read, except for the box that the user asks to tick and the labels that they
//! ask to write down. New tasks are written by `lists`.

use std::collections::BTreeMap;
use std::path::Path;

use owo_git_domain::blame::Blame;
use owo_git_domain::board::away::Branches;
use owo_git_domain::board::lines::{Labelled, SeenLine, labelled, tick};
use owo_git_domain::board::shelf::{Candidate, candidates};
use owo_git_domain::board::{Finding, Listed, paper};
use owo_git_domain::time::rfc3339;
use serde::Serialize;

use super::Workspace;
use super::board::BoardView;
use crate::error::{EngineError, Result};
use crate::git::Git;

/// Files of the project that are looked at by name.
const LISTED: usize = 50_000;
/// Files that are read. Somebody with more plans picks the ones that matter.
const MOST: usize = 60;
const LARGEST: u64 = 512 * 1024;

/// A line in a file of the project, and the same line with other labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LabelChange {
    /// The line as it is now.
    pub line: SeenLine,
    pub new: String,
}

/// The board after a line was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenLine {
    pub board: BoardView,
    /// The line from then on, to take the change back.
    pub line: SeenLine,
}

/// The plans and lists of a project, and whether the board reads them.
pub(super) async fn shelf_of(
    git: &Git,
    choices: &BTreeMap<String, bool>,
) -> Result<Vec<(Candidate, bool)>> {
    let (mut paths, _) = git.files("", LISTED).await?;
    // Nobody looks for files that Git ignores, but the user can choose one.
    for (path, used) in choices {
        if *used && !paths.contains(path) && git.has_file(path).await {
            paths.push(path.clone());
        }
    }
    let found = candidates(&paths).into_iter().map(|file| {
        let used = *choices.get(&file.path).unwrap_or(&file.usual);
        (file, used)
    });
    Ok(found.collect())
}

/// The plans and lists of a project, and everything the chosen ones say.
pub(super) struct Papers {
    pub(super) shelf: Vec<Listed>,
    pub(super) findings: Vec<Finding>,
}

pub(super) async fn read_papers(git: &Git, choices: &BTreeMap<String, bool>) -> Result<Papers> {
    let found = shelf_of(git, choices).await?;
    let shelf = found.iter().map(|(file, used)| Listed {
        path: file.path.clone(),
        used: *used,
    });
    let shelf: Vec<Listed> = shelf.collect();
    let mut findings = Vec::new();
    let used = found.iter().filter(|(_, used)| *used);
    for (file, _) in used.take(MOST) {
        // A file that is no text is none of the user's plans.
        let Ok((text, changed)) = read_text(&git.path().join(&file.path)).await else {
            continue;
        };
        // When a line was written says more than when the file was checked out.
        let blame = git.blame(&file.path, None).await.ok();
        let time = |line: Option<usize>| written(blame.as_ref(), line).unwrap_or(changed.clone());
        findings.extend(paper::read(file, &text, time));
    }
    Ok(Papers { shelf, findings })
}

/// The time of a line, or of the newest one. `None` for what is not committed.
fn written(blame: Option<&Blame>, line: Option<usize>) -> Option<String> {
    let mut blocks = blame?.blocks.iter();
    let Some(line) = line else {
        return blocks
            .map(|block| block.commit.as_ref().map(|_| block.date.clone()))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .max();
    };
    let holds = |first: usize, count: usize| (first..first + count).contains(&line);
    let block = blocks.find(|block| holds(block.first, block.lines.len()))?;
    block.commit.as_ref().map(|_| block.date.clone())
}

pub(super) async fn branches(git: &Git) -> Result<Branches> {
    let found = git.branches().await?;
    let here = found.into_iter().filter(|branch| !branch.remote);
    let mut branches = Branches::default();
    for branch in here {
        if branch.current {
            branches.current = Some(branch.name.clone());
        }
        branches.all.push(branch.name);
    }
    Ok(branches)
}

/// The text of a small file and the time of its last change.
pub(super) async fn read_text(file: &Path) -> Result<(String, String)> {
    let info = tokio::fs::symlink_metadata(file).await?;
    if !info.is_file() || info.len() > LARGEST {
        return Err(EngineError::code("not_text"));
    }
    let text = String::from_utf8(tokio::fs::read(file).await?);
    let text = text.map_err(|_| EngineError::code("not_text"))?;
    let since = info.modified()?.duration_since(std::time::UNIX_EPOCH);
    Ok((text, rfc3339(since.unwrap_or_default().as_secs() as i64)))
}

impl Workspace {
    /// Ticks or clears a box in a file. Nothing else in the file changes, and
    /// nothing at all if it is not certain which line the user has seen.
    pub async fn tick_line(&self, id: &str, seen: &SeenLine, ticked: bool) -> Result<WrittenLine> {
        let id = &self.project_id(id);
        let line = {
            let (git, _guard) = self.git_exclusive(id).await?;
            let _papers = self.boards.papers.wait(id).await;
            let (text, now) = self.find_line(&git, id, seen).await?;
            let new = tick(&now.text, ticked);
            let new = new.ok_or_else(|| EngineError::new("file_changed", &now.path))?;
            write_line(&git, &text, &now, &new).await?
        };
        let board = self.scan_board(id, None, None).await?;
        Ok(WrittenLine { board, line })
    }

    /// What writing labels into a line would change. Nothing is written, so that
    /// the user can look at it first.
    pub async fn plan_labels(
        &self,
        id: &str,
        seen: &SeenLine,
        labels: &[String],
    ) -> Result<LabelChange> {
        let id = &self.project_id(id);
        let (text, line) = self.find_line(&self.git(id)?, id, seen).await?;
        let new = label(&text, &line, labels)?.new;
        Ok(LabelChange { line, new })
    }

    /// Writes the labels into the line that the user has seen.
    pub async fn write_labels(
        &self,
        id: &str,
        seen: &SeenLine,
        labels: &[String],
    ) -> Result<WrittenLine> {
        let id = &self.project_id(id);
        let line = {
            let (git, _guard) = self.git_exclusive(id).await?;
            // A scan in between would find a line that no card belongs to.
            let _papers = self.boards.papers.wait(id).await;
            let (text, now) = self.find_line(&git, id, seen).await?;
            let change = label(&text, &now, labels)?;
            let here = branches(&git).await?;
            let line = write_line(&git, &text, &now, &change.new).await?;
            // The words of the line are the name of the card. With other words
            // it would be a new one, and what the user did to it would be gone.
            self.change_board(id, |board| {
                board.recognise(&change.before, &here);
                board.rename(&change.moved, &change.id, labels);
                Ok(())
            })?;
            line
        };
        let board = self.scan_board(id, None, None).await?;
        Ok(WrittenLine { board, line })
    }

    /// The text of the file, and the line as it is there now.
    async fn find_line(&self, git: &Git, id: &str, seen: &SeenLine) -> Result<(String, SeenLine)> {
        // Only files that the board reads.
        let shelf = self.load_board(id)?.shelf;
        let is_read = |file: &Listed| file.used && file.path == seen.path;
        if !shelf.iter().any(is_read) {
            return Err(EngineError::new("file_changed", &seen.path));
        }
        let text = read_text(&git.path().join(&seen.path)).await;
        let (text, _) = text.map_err(|_| EngineError::new("file_changed", &seen.path))?;
        let line = seen.find_in(&text);
        let line = line.ok_or_else(|| EngineError::new("file_changed", &seen.path))?;
        let now = SeenLine::written(&seen.path, &text, line, &seen.text);
        Ok((text, now))
    }
}

/// `text` is what the file said when the line was found there.
async fn write_line(git: &Git, text: &str, line: &SeenLine, new: &str) -> Result<SeenLine> {
    let (old, lines) = ([line.text.clone()], [new.to_owned()]);
    let edit = git.edit_unchanged(&line.path, text, line.line, &old, &lines);
    edit.await?;
    // It is written now, whatever happens to the file at once.
    let text = read_text(&git.path().join(&line.path)).await;
    let text = text.map(|(text, _)| text).unwrap_or_default();
    Ok(SeenLine::written(&line.path, &text, line.line, new))
}

fn label(text: &str, line: &SeenLine, labels: &[String]) -> Result<Labelled> {
    let file = candidates(std::slice::from_ref(&line.path)).pop();
    let change = file.and_then(|file| labelled(&file, text, line.line, labels));
    change.ok_or_else(|| EngineError::new("file_changed", &line.path))
}
