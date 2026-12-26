//! Lists and plans that got another name since the board was read the last time.
//! What counts as another name is decided in `domain/board/renamed.rs`.

use std::collections::BTreeMap;

use owo_git_domain::board::shelf::candidates;
use owo_git_domain::board::{Board, Finding, Listed, paper};

use super::super::papers::{Papers, read_papers, read_text};
use crate::error::Result;
use crate::git::Git;
use crate::true_path::true_path;

/// New files that nobody has chosen, but that can be the ones that are gone.
const MOST: usize = 60;

/// Reads the plans and lists of a project. One that the board knew under another
/// name is read as well, even if nobody would look for it at its new place. Gives
/// the new names by the old ones.
pub(super) async fn read_renamed(
    git: &Git,
    last: &Board,
    choices: &mut BTreeMap<String, bool>,
) -> Result<(Papers, BTreeMap<String, String>)> {
    let papers = read_papers(git, choices).await?;
    let names = names(git, last, choices, &papers).await;
    let is_unread = |file: &&Listed| !file.used && names.values().any(|name| *name == file.path);
    let unread: Vec<&Listed> = papers.shelf.iter().filter(is_unread).collect();
    if unread.is_empty() {
        return Ok((papers, names));
    }
    choices.extend(unread.into_iter().map(|file| (file.path.clone(), true)));
    Ok((read_papers(git, choices).await?, names))
}

async fn names(
    git: &Git,
    last: &Board,
    choices: &BTreeMap<String, bool>,
    papers: &Papers,
) -> BTreeMap<String, String> {
    let mut gone = Vec::new();
    for path in last.missing_files(&papers.shelf) {
        if is_gone(git, &path, &papers.shelf).await {
            gone.push(path);
        }
    }
    if gone.is_empty() {
        return BTreeMap::new();
    }
    let is_new = |path: &str| last.shelf.iter().all(|file| file.path != path);
    let path = |finding: &Finding| finding.file.as_ref().map(|file| file.path.clone());
    let read = papers.findings.iter();
    let read = read.filter(|finding| path(finding).is_some_and(|path| is_new(&path)));
    let mut new: Vec<Finding> = read.cloned().collect();
    let unread = papers.shelf.iter().filter(|file| !file.used);
    // Whoever has turned a file off does not want to see it.
    let unread = unread.filter(|file| is_new(&file.path) && !choices.contains_key(&file.path));
    let paths: Vec<String> = unread.map(|file| file.path.clone()).take(MOST).collect();
    for file in candidates(&paths) {
        if let Ok((text, _)) = read_text(&git.path().join(&file.path)).await {
            new.extend(paper::read(&file, &text, |_| String::new()));
        }
    }
    last.find_renamed(&gone, &new)
}

/// Git may not list a file that is still there, for example since it is ignored.
async fn is_gone(git: &Git, path: &str, shelf: &[Listed]) -> bool {
    if !git.has_file(path).await {
        return true;
    }
    // Where `TODO.md` and `todo.md` are the same, the old name still works.
    let place = |path: &str| true_path(git.path().join(path)).ok();
    let mut others = shelf.iter().map(|file| &file.path);
    others.any(|other| other.eq_ignore_ascii_case(path) && place(other) == place(path))
}
