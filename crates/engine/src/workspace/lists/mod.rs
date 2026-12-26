//! Writes tasks of the board into a to-do list of the project, if the user asks
//! for it (ADR-0035). Committing the list is a step of its own, so that what is
//! written stays if the commit fails.

mod list;

use owo_git_domain::board::shelf::{Kind, candidates};
use owo_git_domain::board::writing::{HEADING, Task, loses_note};
use owo_git_domain::board::{Board, Finding, Origin, Stage};
use owo_git_domain::diff::FileDiff;
use owo_git_domain::leaks::Reach;
use owo_git_domain::status::{ChangeKind, Status};
use serde::{Deserialize, Serialize};

use super::board::{BoardView, now};
use super::cards::check_words;
use super::papers::{branches, shelf_of};
use super::{Before, Workspace};
use crate::error::{EngineError, Result};
use crate::git::Git;
use list::{List, Written};

/// Where a project without a list can get one.
const NEW_LISTS: [&str; 2] = ["TODO.md", "docs/TODO.md"];

/// What the user wants to have in the list: something new, or cards.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskWish {
    /// `None` takes the first list there is.
    pub path: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    /// The column for the new one.
    pub stage: Stage,
    #[serde(default)]
    pub cards: Vec<String>,
    /// Those of them that become one with the line that says the same.
    #[serde(default)]
    pub merge: Vec<String>,
    /// [`TaskPlan::seen`]. Without it, nothing is written.
    #[serde(default)]
    pub seen: Option<String>,
}

/// A list that tasks can be written into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskPlace {
    pub path: String,
    /// It would be created otherwise.
    pub exists: bool,
    /// Whether the board reads it already.
    pub used: bool,
}

/// The list has the same task already.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SameTask {
    /// `None` for the new one.
    pub card: Option<String>,
    /// The card that stands for the line.
    pub there: String,
    pub line: usize,
    pub title: String,
    /// The note of the card is not in the list and would be gone.
    pub loses_note: bool,
}

/// Why the list cannot be committed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hinder {
    /// A merge or rebase is not finished.
    Operation,
    /// No branch is checked out.
    Detached,
    Ignored,
}

/// What writing the tasks would change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskPlan {
    pub places: Vec<TaskPlace>,
    pub path: String,
    pub branch: Option<String>,
    /// The number of the first new line.
    pub line: usize,
    /// The heading above it. Empty if there is none.
    pub under: String,
    pub lines: Vec<String>,
    pub same: Vec<SameTask>,
    /// What else is not committed in the file, and would be with it.
    pub pending: Vec<FileDiff>,
    pub hinder: Option<Hinder>,
    /// The file as it is now. Whoever writes says that they have seen this.
    pub seen: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenTasks {
    pub board: BoardView,
    pub path: String,
    pub branch: Option<String>,
    /// The cards that stand for them now.
    pub cards: Vec<String>,
}

impl Workspace {
    /// Nothing is written.
    pub async fn plan_tasks(&self, id: &str, wish: &TaskWish) -> Result<TaskPlan> {
        let id = &self.project_id(id);
        let git = self.git(id)?;
        let board = self.load_board(id)?;
        let places = places(&git, &board).await?;
        let chosen = |place: &&TaskPlace| wish.path.as_ref() == Some(&place.path);
        let place = places.iter().find(chosen).or(places.first());
        let place = place.ok_or_else(|| EngineError::code("bad_request"))?;
        let list = List::open(&git, place.clone()).await?;
        let (fresh, same) = list.sort_out(tasks(&board, wish)?);
        let new = list.with(&fresh)?.0;
        let status = git.status().await?;
        let same = same.into_iter().map(|(task, finding)| SameTask {
            line: finding
                .file
                .as_ref()
                .and_then(|file| file.line)
                .unwrap_or(0),
            loses_note: loses_note(&task, finding),
            title: finding.title.clone(),
            there: finding.id.clone(),
            card: task.card,
        });
        let same = same.collect();
        let mut plan = TaskPlan {
            path: list.place.path.clone(),
            branch: status.branch.clone(),
            line: new.tasks.first().map_or(new.after + 1, |line| *line),
            under: new.under,
            lines: new.lines,
            seen: list.stamp(),
            same,
            pending: pending(&git, &status, &list.place.path).await?,
            hinder: hinder(&git, &status, &list.place.path).await?,
            places,
        };
        if !list.place.exists {
            let heading = HEADING.lines().map(str::to_owned);
            plan.lines = heading.chain(plan.lines).collect();
            plan.under.clear();
        }
        Ok(plan)
    }

    /// Writes them, reads the file again, and only then lets the cards of this
    /// program go. If anything is wrong, the new lines are taken out again.
    pub async fn write_tasks(&self, id: &str, wish: &TaskWish) -> Result<WrittenTasks> {
        let id = &self.project_id(id);
        if let Some(title) = &wish.title {
            check_words(title, "")?;
        }
        let (git, guard) = self.git_exclusive(id).await?;
        // A scan in between would not know the new lines, and drop their cards.
        let papers = self.boards.papers.wait(id).await;
        let board = self.load_board(id)?;
        let places = places(&git, &board).await?;
        let chosen = |place: &TaskPlace| wish.path.as_ref() == Some(&place.path);
        let place = places.into_iter().find(chosen);
        let place = place.ok_or_else(|| EngineError::code("bad_request"))?;
        let path = place.path.clone();
        let list = List::open(&git, place).await?;
        if wish.seen.as_ref() != Some(&list.stamp()) {
            return Err(EngineError::new("file_changed", path));
        }
        let (fresh, same) = list.sort_out(tasks(&board, wish)?);
        // The user decides about each of them. A new one came in between.
        let agreed = |task: &Task| task.card.as_ref().is_some_and(|id| wish.merge.contains(id));
        if let Some((_, finding)) = same.iter().find(|(task, _)| !agreed(task)) {
            return Err(EngineError::new("task_known", &finding.title));
        }
        if fresh.is_empty() && same.is_empty() {
            return Err(EngineError::code("bad_request"));
        }
        let branch = git.status().await?.branch;
        let here = branches(&git).await?;
        let (undo, written) = match fresh.is_empty() {
            true => (None, Written::default()),
            false => {
                let (undo, written) = list.write(&git, &fresh).await?;
                (Some(undo), written)
            }
        };
        let Written { found, moved, all } = written;
        let merged = same.into_iter().map(|(task, one)| {
            let id = moved.get(&one.id).unwrap_or(&one.id).clone();
            (task, Finding { id, ..one.clone() })
        });
        let settled: Vec<(Task, Finding)> = fresh.into_iter().zip(found).chain(merged).collect();
        let cards = settled.iter().map(|(_, one)| one.id.clone()).collect();
        let used = list.place.used;
        let saved = self.change_board(id, |board| {
            if !used {
                board.files.insert(path.clone(), true);
            }
            // Its cards get the ids of their lines, before the new ones come.
            board.recognise(&list.findings, &here);
            board.renumber(&moved);
            for (task, finding) in settled {
                board.settle(&task, finding, branch.as_deref(), &now());
            }
            board.follow_lines(&all);
            Ok(())
        });
        let saved = match (saved, undo) {
            (Err(error), Some(undo)) => {
                undo.carry_out(&git).await;
                return Err(error);
            }
            (saved, _) => saved?,
        };
        drop((guard, papers));
        // It is written now, so a problem with something else is no failure.
        let scanned = self.scan_board(id, None, None).await;
        if let Err(error) = &scanned {
            tracing::warn!(code = error.code, "board not read after writing a task");
        }
        Ok(WrittenTasks {
            board: scanned.unwrap_or(saved),
            path,
            branch,
            cards,
        })
    }

    /// Commits this one file and nothing else.
    pub async fn commit_list(
        &self,
        id: &str,
        path: &str,
        message: &str,
        accepted: &[String],
        seen: Option<&str>,
    ) -> Result<String> {
        let id = &self.project_id(id);
        if candidates(&[path.to_owned()]).is_empty() {
            return Err(EngineError::new("bad_request", path));
        }
        let (git, _guard) = self.git_exclusive(id).await?;
        git.is_still(seen).await?;
        if git.status().await?.branch.is_none() {
            return Err(EngineError::code("git_detached"));
        }
        let before = Before::CommitFile {
            path: path.to_owned(),
        };
        self.stop_secrets(id, &before, accepted).await?;
        git.commit_folder(path, message).await
    }

    /// Who can read what is pushed from this project.
    pub async fn readers(&self, id: &str) -> Result<Reach> {
        let id = &self.project_id(id);
        let git = self.git(id)?;
        let Ok(name) = git.default_remote().await else {
            return Ok(Reach::Local);
        };
        let remotes = git.remotes().await?;
        let Some(remote) = remotes.into_iter().find(|remote| remote.name == name) else {
            return Ok(Reach::Local);
        };
        let address = remote.push_url.unwrap_or(remote.url);
        Ok(self.readers_of(&address).await.unwrap_or(Reach::Unknown))
    }
}

/// The new one or the chosen cards. Only what the user wrote down here can move.
fn tasks(board: &Board, wish: &TaskWish) -> Result<Vec<Task>> {
    let title = wish.title.as_deref().map(str::trim).unwrap_or_default();
    let new = (!title.is_empty()).then(|| Task::typed(title, wish.stage));
    let cards = wish.cards.iter().map(|id| {
        let card = board
            .card(id)
            .ok_or_else(|| EngineError::new("unknown_card", id))?;
        let is_own = card.origin == Origin::Manual && card.stage != Stage::Dropped;
        is_own
            .then(|| Task::of(card))
            .ok_or_else(|| EngineError::new("bad_request", id))
    });
    new.map(Ok).into_iter().chain(cards).collect()
}

/// Lists with a card for each box. The ones that the board reads come first, and
/// then the ones that are not deep in a folder.
async fn places(git: &Git, board: &Board) -> Result<Vec<TaskPlace>> {
    let shelf = shelf_of(git, &board.files).await?;
    let lists = shelf
        .into_iter()
        .filter(|(file, _)| file.kind == Kind::List);
    let mut places: Vec<TaskPlace> = lists
        .map(|(file, used)| TaskPlace {
            path: file.path,
            exists: true,
            used,
        })
        .collect();
    places.sort_by_key(|place| (!place.used, place.path.matches('/').count()));
    if places.is_empty() {
        for path in NEW_LISTS {
            places.push(TaskPlace {
                path: path.to_owned(),
                // Git may ignore it, so it was not in the list above.
                exists: git.has_file(path).await,
                used: false,
            });
        }
    }
    Ok(places)
}

async fn hinder(git: &Git, status: &Status, path: &str) -> Result<Option<Hinder>> {
    Ok(if git.operation().await?.is_some() {
        Some(Hinder::Operation)
    } else if status.branch.is_none() {
        Some(Hinder::Detached)
    } else if git.ignore_reason(path).await?.is_some() {
        Some(Hinder::Ignored)
    } else {
        None
    })
}

async fn pending(git: &Git, status: &Status, path: &str) -> Result<Vec<FileDiff>> {
    let mut found = Vec::new();
    for (files, staged) in [(&status.staged, true), (&status.unstaged, false)] {
        for file in files.iter().filter(|file| file.path == path) {
            let is_new = file.kind == ChangeKind::Untracked;
            found.push(git.file_diff(path, staged, is_new).await?);
        }
    }
    Ok(found)
}
