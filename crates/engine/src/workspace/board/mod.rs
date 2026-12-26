//! The board of a project: reads conversations, applies the rules, saves the
//! result. Only `summarize_board` and `propose_names` send anything away, under
//! the same conditions as every other AI feature.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::board::find::{Context, find};
use owo_git_domain::board::lookup::{Hit, Shown, lookup};
use owo_git_domain::board::numbering::Moved;
use owo_git_domain::board::order::Rule;
use owo_git_domain::board::question::question;
use owo_git_domain::board::summary::SummaryReply;
use owo_git_domain::board::{Board, Card, Listed, Overview};
use owo_git_domain::diff::fingerprint;
use owo_git_domain::model::Language;
use owo_git_domain::redact::Masked;
use owo_git_domain::time::{rfc3339, rfc3339_exact};
use owo_git_domain::usage::Feature;
use serde::Serialize;
use serde_json::{Value, json};

use super::locks::Named;
use super::papers::{branches, read_papers};
use super::trees::Look;
use super::{Workspace, lock};
use crate::ai::{Effort, Message, ProgressSender, Request, Speaker, reply::json_part};
use crate::error::{EngineError, Result};
use crate::git::LogQuery;
use crate::store::Home;
use crate::talks::Library;

mod away;
mod claims;
mod files;
mod names;
mod trash;

pub use away::AwayView;
use away::away_view;
pub use claims::ClaimWish;
use files::{read_board, write_board};
pub use names::NamingCost;
pub use trash::{RemovedTalks, SeenTalk, TrashNews, TrashedView};

/// Open work without news for this long is resting.
const RESTING_AFTER: i64 = 3 * 86_400;
/// Commits that are compared with what was left open.
const COMMITS: u32 = 1_000;
/// Roughly 20,000 tokens: small enough for a model on this computer.
const SUMMARY_CHARS: usize = 60_000;

pub(super) struct Boards {
    pub(super) library: Library,
    /// A board is read, changed and saved as a whole.
    saving: Mutex<()>,
    /// One scan of a project after the other. One that began earlier would
    /// otherwise write an older state over a newer one.
    scans: Named,
    /// Held from reading the files of a project until the board knows what
    /// they say, and from writing one until the board knows that. In between,
    /// a card would belong to a line that is not there.
    pub(super) papers: Named,
    /// The last cards that were removed from each project, and their places.
    /// Only for "Undo", so they are not saved.
    pub(super) removed: Mutex<HashMap<String, Vec<(usize, Card)>>>,
}

impl Boards {
    pub fn new(home: &Home) -> Self {
        Boards {
            library: Library::new(home),
            saving: Mutex::default(),
            scans: Named::default(),
            papers: Named::default(),
            removed: Mutex::default(),
        }
    }
}

/// A board as it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BoardView {
    pub cards: Vec<Shown>,
    /// `None` until conversations were read for the first time.
    pub scanned_at: Option<String>,
    pub talks: usize,
    pub overview: Option<Overview>,
    pub above: Option<AboveView>,
    /// Plans and to-do lists in the project.
    pub files: Vec<Listed>,
    pub order: OrderView,
    /// Conversations that came to nothing.
    pub trash: Vec<TrashedView>,
    /// Those that came there since the user was told.
    pub trash_news: TrashNews,
    /// Tasks in files of other branches, by branch and file.
    pub away: Vec<AwayView>,
    /// Grows when cards get other ids. Whoever names a card says which number
    /// they have seen.
    pub numbering: u64,
    /// The ids that mean another card since the number before, or none that
    /// anybody could name.
    pub moved: Moved,
    /// The file of this program with the board.
    pub kept_in: String,
}

/// How the cards are sorted, with all that is needed to go back to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OrderView {
    pub rule: Rule,
    pub mine: Vec<String>,
    /// When a model proposed an order. `None` if there is none.
    pub suggested_at: Option<String>,
}

/// The folder above, if conversations were held there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AboveView {
    pub folder: String,
    pub talks: usize,
    pub used: bool,
}

impl BoardView {
    fn new(board: &Board, project: &Path, file: &Path) -> Self {
        let name = project.parent().and_then(Path::file_name);
        BoardView {
            above: (board.above.talks > 0).then(|| AboveView {
                folder: name.unwrap_or_default().to_string_lossy().into_owned(),
                talks: board.above.talks,
                used: board.above.used,
            }),
            cards: board.shown(),
            scanned_at: board.scanned_at.clone(),
            talks: board.talks,
            overview: board.overview.clone(),
            files: board.shelf.clone(),
            trash: board.more.trash.iter().map(TrashedView::from).collect(),
            trash_news: TrashNews::of(board),
            away: away_view(&board.more.away),
            numbering: board.more.numbering.number,
            moved: board.more.numbering.moved.clone(),
            kept_in: file.display().to_string(),
            order: OrderView {
                rule: board.more.order,
                mine: board.more.mine.clone(),
                suggested_at: board.more.suggested.as_ref().map(|list| list.at.clone()),
            },
        }
    }
}

impl Workspace {
    pub fn board(&self, id: &str) -> Result<BoardView> {
        let project = PathBuf::from(self.project(id)?.path);
        let file = self.board_file(id)?;
        let mut board = self.load_board(id)?;
        self.follow_tasks(id, &mut board);
        Ok(BoardView::new(&board, &project, &file))
    }

    /// Reads the conversations about a project and its plans, and brings the
    /// board up to date. `above` decides about the folder above from now on, and
    /// `files` about single files.
    pub async fn scan_board(
        &self,
        id: &str,
        above: Option<bool>,
        files: Option<BTreeMap<String, bool>>,
    ) -> Result<BoardView> {
        let id = &self.project_id(id);
        let _turn = self.boards.scans.wait(id).await;
        let mut board = self.load_board(id)?;
        board.above.wanted = above.or(board.above.wanted);
        // Until somebody agrees or refuses, conversations stay out of it.
        let settings = self.settings();
        let decided = settings.read_claude.is_some() || settings.read_codex.is_some();
        let (talks, trash) = match decided {
            true => self.sorted_talks(id, Look::Whole, &mut board).await?,
            false => (Vec::new(), board.more.trash.clone()),
        };
        let folder = board.above;
        let query = LogQuery {
            limit: COMMITS,
            all: true,
            ..LogQuery::default()
        };
        let git = self.git(id)?;
        let commits = git.log(&query).await?.into_iter();
        let seconds = now_seconds();
        let context = Context {
            resting_before: rfc3339(seconds - RESTING_AFTER),
            commits: commits
                .map(|commit| (commit.date, commit.subject))
                .collect(),
        };
        let mut findings = find(&talks, &context);
        let branches = branches(&git).await?;
        // The conversations took a while. Nobody writes a task from here on
        // until it is on the board, but other work with Git goes on.
        let _papers = self.boards.papers.wait(id).await;
        let known = self.load_board(id)?.files;
        let mut wanted = files.unwrap_or_default();
        let mut choices = known.clone();
        choices.extend(wanted.clone());
        let (shelf, papers) = read_papers(&git, &choices).await?;
        // Another branch can have other files, and the choice about them stays.
        wanted.retain(|path, _| {
            known.contains_key(path) || shelf.iter().any(|file| file.path == *path)
        });
        tracing::info!(
            talks = talks.len(),
            trash = trash.len(),
            open = findings.open.len(),
            settled = findings.settled.len(),
            files = papers.len(),
            "board"
        );
        findings.open.extend(papers);
        self.change_board(id, |board| {
            board.above = folder;
            board.files.extend(wanted);
            board.shelf = shelf;
            board.throw_away(trash);
            if decided {
                board.join_talks(&findings.open, &talks);
                board.know(&talks);
            }
            board.recognise(&findings.open, &branches);
            board.leave(&findings.open, &branches);
            board.merge(findings, decided.then_some(talks.len()), &rfc3339(seconds));
            board.come_back(&branches, &rfc3339(seconds));
            Ok(())
        })
    }

    /// Earlier cards and requests that resemble `text`.
    pub async fn look_up(&self, id: &str, text: &str) -> Result<Vec<Hit>> {
        let mut board = self.load_board(id)?;
        let talks = self.sorted_talks(id, Look::Whole, &mut board).await?.0;
        Ok(lookup(text, &board, &talks))
    }

    /// Lets the model tidy up. The conversations are read again first.
    pub async fn summarize_board(
        &self,
        id: &str,
        language: Language,
        progress: &ProgressSender,
    ) -> Result<BoardView> {
        let repo = self.project(id)?;
        // Before the work, so that a missing permission is asked for at once.
        let model = self.model_for(&repo).await?;
        self.scan_board(id, None, None).await?;
        let mut board = self.load_board(id)?;
        let talks = self.sorted_talks(id, Look::Whole, &mut board).await?.0;
        let mut asked = question(language, &repo.name, &talks, &board, SUMMARY_CHARS);
        if asked.talks.is_empty() {
            return Err(EngineError::code("no_conversations"));
        }
        asked.user = Masked::default().mask(&asked.user);
        let request = Request {
            system: asked.system.clone(),
            messages: vec![Message {
                speaker: Speaker::User,
                text: asked.user.clone(),
            }],
            schema: Some(schema()),
            effort: Effort::Medium,
            tools: Vec::new(),
            rounds: Vec::new(),
        };
        let reply = self.ask(&model, &request, progress, id, Feature::Board);
        let reply = reply.await?.text;
        let reply: SummaryReply = serde_json::from_str(json_part(&reply))
            .map_err(|error| EngineError::new("ai_bad_reply", error.to_string()))?;
        self.change_board(id, |board| {
            board.apply_summary(reply, &asked, &now());
            Ok(())
        })
    }

    /// Takes back what the model did.
    pub fn forget_summary(&self, id: &str) -> Result<BoardView> {
        self.change_board(id, |board| {
            board.forget_summary();
            Ok(())
        })
    }

    fn board_file(&self, id: &str) -> Result<PathBuf> {
        // Also makes sure that the id is one of ours and not a path.
        let id = self.project(id)?.id;
        Ok(self.home.data.join("boards").join(format!("{id}.json")))
    }

    pub(super) fn load_board(&self, id: &str) -> Result<Board> {
        let file = self.board_file(id)?;
        let _saving = lock(&self.boards.saving);
        Ok(read_board(&file)?.board)
    }

    pub(super) fn change_board(
        &self,
        id: &str,
        change: impl FnOnce(&mut Board) -> Result<()>,
    ) -> Result<BoardView> {
        let file: &Path = &self.board_file(id)?;
        let project = PathBuf::from(self.project(id)?.path);
        let _saving = lock(&self.boards.saving);
        let before = read_board(file)?;
        let mut board = before.board.clone();
        change(&mut board)?;
        self.follow_tasks(id, &mut board);
        if board != before.board {
            write_board(file, &before, &board)?;
        }
        Ok(BoardView::new(&board, &project, file))
    }
}

fn since_1970() -> std::time::Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

pub(super) fn now_seconds() -> i64 {
    since_1970().as_secs() as i64
}

pub(super) fn now_nanos() -> u128 {
    since_1970().as_nanos()
}

pub(super) fn now() -> String {
    rfc3339(now_seconds())
}

/// Now, for lists in which two things can happen within one second.
pub(super) fn now_exactly() -> String {
    rfc3339_exact(since_1970().as_millis() as i64)
}

/// An id for something that begins now.
pub(super) fn fingerprint_now(text: &str) -> String {
    fingerprint(format!("{} {text}", now_nanos()).as_bytes())
}

fn schema() -> Value {
    let numbers = json!({ "type": "array", "items": { "type": "integer" } });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["overview", "cards", "order"],
        "properties": {
            "overview": { "type": "string" },
            "order": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["card", "reason"],
                    "properties": {
                        "card": { "type": "string" },
                        "reason": { "type": "string" }
                    }
                }
            },
            "cards": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["title", "note", "stage", "conversations", "replaces"],
                    "properties": {
                        "title": { "type": "string" },
                        "note": { "type": "string" },
                        "stage": { "type": "string", "enum": ["idea", "planned", "doing", "done"] },
                        "conversations": numbers,
                        "replaces": numbers
                    }
                }
            }
        }
    })
}
