//! Plans and to-do lists in the files of a project, for its board. They are only
//! read, except for the box that the user asks to tick and the labels that they
//! ask to write down. New tasks are written by `lists`.

use std::collections::BTreeMap;
use std::path::Path;

use owo_git_domain::blame::Blame;
use owo_git_domain::board::away::Branches;
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::board::shelf::{Candidate, candidates};
use owo_git_domain::board::{Board, Finding, Listed, paper};
use owo_git_domain::time::rfc3339;
use serde::Serialize;

use super::Workspace;
use super::board::BoardView;
use super::cards::{id_in_file, id_now};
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
    pub path: String,
    /// Counted from one.
    pub line: usize,
    pub old: String,
    pub new: String,
    /// The id that the card gets by it.
    pub card: String,
    /// Every card that gets another id, from the old one to the new one.
    #[serde(skip)]
    pub moved: BTreeMap<String, String>,
    /// What the file says before the change, and the id that the card has there.
    #[serde(skip)]
    pub before: (Vec<Finding>, String),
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

/// Everything the chosen files say.
pub(super) async fn read_papers(
    git: &Git,
    choices: &BTreeMap<String, bool>,
) -> Result<(Vec<Listed>, Vec<Finding>)> {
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
    Ok((shelf, findings))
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
    /// Ticks or clears the box of a card in its file. Nothing else in the file
    /// changes, and nothing at all if the box is no longer there.
    pub async fn tick_card(
        &self,
        id: &str,
        card: impl Into<CardRef>,
        ticked: bool,
    ) -> Result<BoardView> {
        let id = &self.project_id(id);
        {
            let (git, _guard) = self.git_exclusive(id).await?;
            let _papers = self.boards.papers.wait(id).await;
            // No reading gives the cards other ids before the line is changed.
            let board = self.load_board(id)?;
            let card = &id_in_file(&board, &card.into())?;
            let path = box_of(&board, card)?;
            let gone = || EngineError::new("file_changed", &path);
            let file = candidates(std::slice::from_ref(&path)).pop();
            let (text, _) = read_text(&git.path().join(&path)).await?;
            let findings = paper::read(&file.ok_or_else(gone)?, &text, |_| String::new());
            // The file can be newer than the board. If the line above got a mark
            // since then, this one has its id there.
            let place = board.finding_of(card, &findings);
            let line = place.and_then(|finding| finding.file.as_ref()?.line);
            let line = line.ok_or_else(gone)?;
            let old = text.lines().nth(line - 1).ok_or_else(gone)?.to_owned();
            let new = paper::tick(&old, ticked).ok_or_else(gone)?;
            git.edit_lines(&path, line, &[old], &[new]).await?;
        }
        self.scan_board(id, None, None).await
    }

    /// What writing labels into the file of a card would change. Nothing is
    /// written, so that the user can look at it first.
    pub async fn labels_in_file(
        &self,
        id: &str,
        card: impl Into<CardRef>,
        labels: &[String],
    ) -> Result<LabelChange> {
        let id = &self.project_id(id);
        let git = self.git(id)?;
        let board = self.load_board(id)?;
        let card = id_now(&board, &card.into())?;
        find_label_change(&git, &board, &card, labels).await
    }

    /// Writes the labels into the line that the user has seen as `old`.
    pub async fn write_labels(
        &self,
        id: &str,
        card: impl Into<CardRef>,
        labels: &[String],
        old: &str,
    ) -> Result<BoardView> {
        let id = &self.project_id(id);
        {
            let (git, _guard) = self.git_exclusive(id).await?;
            // A scan in between would find a line that no card belongs to.
            let _papers = self.boards.papers.wait(id).await;
            let board = self.load_board(id)?;
            let card = id_in_file(&board, &card.into())?;
            let change = find_label_change(&git, &board, &card, labels).await?;
            if change.old != old {
                return Err(EngineError::new("file_changed", change.path));
            }
            let (before, after) = (change.old.clone(), change.new.clone());
            git.edit_lines(&change.path, change.line, &[before], &[after])
                .await?;
            // The words of the line are the name of the card. With other words
            // it would be a new one, and what the user did to it would be gone.
            self.change_board(id, |board| {
                let (findings, card) = &change.before;
                board.recognise(findings);
                board.rename(&change.moved, card, labels);
                Ok(())
            })?;
        }
        self.scan_board(id, None, None).await
    }
}

async fn find_label_change(
    git: &Git,
    board: &Board,
    card: &str,
    labels: &[String],
) -> Result<LabelChange> {
    let card = board
        .card(card)
        .ok_or_else(|| EngineError::new("unknown_card", card))?;
    // A card for old ticks stands for many lines.
    let file = card.file.as_ref();
    let file = file.filter(|_| card.more.finished.is_empty());
    let path = &file.ok_or_else(|| EngineError::code("bad_request"))?.path;
    let gone = || EngineError::new("file_changed", path);
    let file = candidates(std::slice::from_ref(path)).pop();
    let file = file.ok_or_else(gone)?;
    let (text, _) = read_text(&git.path().join(path)).await?;
    let mut wanted = card.clone();
    wanted.set_labels(labels);
    let findings = paper::read(&file, &text, |_| String::new());
    let now = board.finding_of(&card.id, &findings).ok_or_else(gone)?;
    let now = now.id.clone();
    let found = paper::labelled(&file, &text, &now, &wanted.labels);
    let found = found.ok_or_else(gone)?;
    Ok(LabelChange {
        path: path.clone(),
        line: found.line,
        old: found.old,
        new: found.new,
        card: found.card,
        moved: found.moved,
        before: (findings, now),
    })
}

/// The file of the box that a card stands for.
fn box_of(board: &Board, card: &str) -> Result<String> {
    let card = board
        .card(card)
        .ok_or_else(|| EngineError::new("unknown_card", card))?;
    let file = card.file.as_ref().filter(|file| file.line.is_some());
    let none = || EngineError::code("bad_request");
    file.map(|file| file.path.clone()).ok_or_else(none)
}
