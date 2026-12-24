//! Plans and to-do lists in the files of a project, for its board. They are only
//! read, except for the one box that the user asks to tick.

use std::collections::BTreeMap;
use std::path::Path;

use owo_git_domain::blame::Blame;
use owo_git_domain::board::shelf::candidates;
use owo_git_domain::board::{Finding, Listed, paper};
use owo_git_domain::time::rfc3339;

use super::Workspace;
use super::board::BoardView;
use crate::error::{EngineError, Result};
use crate::git::Git;

/// Files of the project that are looked at by name.
const LISTED: usize = 50_000;
/// Files that are read. Somebody with more plans picks the ones that matter.
const MOST: usize = 60;
const LARGEST: u64 = 512 * 1024;

/// Everything the chosen files say.
pub(super) async fn read_papers(
    git: &Git,
    choices: &BTreeMap<String, bool>,
) -> Result<(Vec<Listed>, Vec<Finding>)> {
    let (paths, _) = git.files("", LISTED).await?;
    let found = candidates(&paths);
    let shelf = found.iter().map(|file| Listed {
        path: file.path.clone(),
        used: *choices.get(&file.path).unwrap_or(&file.usual),
    });
    let shelf: Vec<Listed> = shelf.collect();
    let mut findings = Vec::new();
    let used = found.iter().zip(&shelf).filter(|(_, listed)| listed.used);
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

/// The text of a small file and the time of its last change.
async fn read_text(file: &Path) -> Result<(String, String)> {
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
    pub async fn tick_card(&self, id: &str, card: &str, ticked: bool) -> Result<BoardView> {
        let path = self.box_of(id, card)?;
        {
            let (git, _guard) = self.git_exclusive(id).await?;
            let gone = || EngineError::new("file_changed", &path);
            let file = candidates(std::slice::from_ref(&path)).pop();
            let (text, _) = read_text(&git.path().join(&path)).await?;
            let findings = paper::read(&file.ok_or_else(gone)?, &text, |_| String::new());
            let place = findings.into_iter().find(|finding| finding.id == card);
            let line = place.and_then(|finding| finding.file?.line);
            let line = line.ok_or_else(gone)?;
            let old = text.lines().nth(line - 1).ok_or_else(gone)?.to_owned();
            let new = paper::tick(&old, ticked).ok_or_else(gone)?;
            git.edit_lines(&path, line, &[old], &[new]).await?;
        }
        self.scan_board(id, None, None).await
    }

    /// The file of the box that a card stands for.
    fn box_of(&self, id: &str, card: &str) -> Result<String> {
        let board = self.load_board(id)?;
        let card = board
            .card(card)
            .ok_or_else(|| EngineError::new("unknown_card", card))?;
        let file = card.file.as_ref().filter(|file| file.line.is_some());
        let none = || EngineError::code("bad_request");
        file.map(|file| file.path.clone()).ok_or_else(none)
    }
}
