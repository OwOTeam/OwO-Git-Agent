//! The board of a project: reads conversations, applies the rules, saves the
//! result. Only `summarize_board` sends anything away, under the same
//! conditions as every other AI feature.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::board::find::{Context, find};
use owo_git_domain::board::lookup::{Hit, Shown, lookup};
use owo_git_domain::board::question::question;
use owo_git_domain::board::summary::SummaryReply;
use owo_git_domain::board::{Above, Agent, Board, Card, Origin, Overview, Stage, Talk};
use owo_git_domain::diff::fingerprint;
use owo_git_domain::model::Language;
use owo_git_domain::redact::Masked;
use owo_git_domain::time::rfc3339;
use owo_git_domain::usage::Feature;
use serde::Serialize;
use serde_json::{Value, json};

use super::{Workspace, lock};
use crate::ai::{Effort, Message, ProgressSender, Request, Speaker, reply::json_part};
use crate::error::{EngineError, Result};
use crate::git::{Git, LogQuery};
use crate::store::{Home, read_json, write_json};
use crate::talks::{Library, Place, Source};

/// Open work without news for this long is resting.
const RESTING_AFTER: i64 = 3 * 86_400;
/// Commits that are compared with what was left open.
const COMMITS: u32 = 1_000;
/// Roughly 20,000 tokens: small enough for a model on this computer.
const SUMMARY_CHARS: usize = 60_000;
/// A folder with more repositories is a collection and not one product.
const PRODUCT_REPOSITORIES: usize = 4;
const MAX_TITLE: usize = 200;
const MAX_NOTE: usize = 4_000;

pub(super) struct Boards {
    pub(super) library: Library,
    /// A board is read, changed and saved as a whole.
    saving: Mutex<()>,
}

impl Boards {
    pub fn new(home: &Home) -> Self {
        Boards {
            library: Library::new(home),
            saving: Mutex::default(),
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
}

/// The folder above, if conversations were held there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AboveView {
    pub folder: String,
    pub talks: usize,
    pub used: bool,
}

impl BoardView {
    fn new(board: &Board, project: &Path) -> Self {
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
        }
    }
}

impl Workspace {
    pub fn board(&self, id: &str) -> Result<BoardView> {
        let project = PathBuf::from(self.repo(id)?.path);
        Ok(BoardView::new(&self.load_board(id)?, &project))
    }

    /// Reads the conversations about a project and brings the board up to date.
    /// `above` decides about the folder above from now on.
    pub async fn scan_board(&self, id: &str, above: Option<bool>) -> Result<BoardView> {
        let settings = self.settings();
        if settings.read_claude.is_none() && settings.read_codex.is_none() {
            // Nobody has agreed or refused yet. What is there stays.
            return self.board(id);
        }
        let mut folder = self.load_board(id)?.above;
        folder.wanted = above.or(folder.wanted);
        let talks = self.talks(id, &mut folder).await?;
        let query = LogQuery {
            limit: COMMITS,
            all: true,
            ..LogQuery::default()
        };
        let commits = self.git(id)?.log(&query).await?.into_iter();
        let seconds = now_seconds();
        let context = Context {
            resting_before: rfc3339(seconds - RESTING_AFTER),
            commits: commits
                .map(|commit| (commit.date, commit.subject))
                .collect(),
        };
        let findings = find(&talks, &context);
        tracing::info!(
            talks = talks.len(),
            open = findings.open.len(),
            settled = findings.settled.len(),
            "board"
        );
        self.change_board(id, |board| {
            board.above = folder;
            board.merge(findings, talks.len(), &rfc3339(seconds));
            Ok(())
        })
    }

    pub fn add_card(&self, id: &str, title: &str, note: &str, stage: Stage) -> Result<BoardView> {
        check_words(title, note)?;
        self.change_board(id, |board| {
            // The time alone is not enough: two cards can come at once.
            let seed = format!("{} {} {title}", now_nanos(), board.cards.len());
            let id = fingerprint(seed.as_bytes());
            board
                .cards
                .push(Card::manual(id, title, note, stage, &now()));
            Ok(())
        })
    }

    pub fn change_card(
        &self,
        id: &str,
        card: &str,
        title: &str,
        note: &str,
        stage: Stage,
    ) -> Result<BoardView> {
        check_words(title, note)?;
        self.change_board(id, |board| {
            find_card(board, card)?.change(title, note, stage, &now());
            Ok(())
        })
    }

    /// Only for cards written by hand. The others would come back with the
    /// next scan, so they are moved to "dropped" instead.
    pub fn remove_card(&self, id: &str, card: &str) -> Result<BoardView> {
        self.change_board(id, |board| {
            if find_card(board, card)?.origin != Origin::Manual {
                return Err(EngineError::code("bad_request"));
            }
            board.cards.retain(|other| other.id != card);
            Ok(())
        })
    }

    /// Earlier cards and requests that resemble `text`.
    pub async fn look_up(&self, id: &str, text: &str) -> Result<Vec<Hit>> {
        let mut board = self.load_board(id)?;
        let talks = self.talks(id, &mut board.above).await?;
        Ok(lookup(text, &board, &talks))
    }

    /// Lets the model tidy up. The conversations are read again first.
    pub async fn summarize_board(
        &self,
        id: &str,
        language: Language,
        progress: &ProgressSender,
    ) -> Result<BoardView> {
        let repo = self.repo(id)?;
        // Before the work, so that a missing permission is asked for at once.
        let model = self.model_for(&repo).await?;
        self.scan_board(id, None).await?;
        let mut board = self.load_board(id)?;
        let talks = self.talks(id, &mut board.above).await?;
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

    /// Agents whose conversations the user lets this program read.
    fn allowed_agents(&self) -> Vec<Agent> {
        let settings = self.settings();
        let answers = [
            (Agent::Claude, settings.read_claude),
            (Agent::Codex, settings.read_codex),
        ];
        let allowed = answers
            .into_iter()
            .filter(|(_, answer)| *answer == Some(true));
        allowed.map(|(agent, _)| agent).collect()
    }

    /// Where conversations could be read. The answers are in the settings.
    pub async fn talk_sources(&self) -> Result<Vec<Source>> {
        self.boards.library.sources().await
    }

    pub(super) async fn talks(&self, id: &str, above: &mut Above) -> Result<Vec<Talk>> {
        let repo = self.repo(id)?;
        let project = PathBuf::from(&repo.path);
        // Agents often work in further checkouts of the same repository.
        let mut folders = Git::new(&repo.path).worktrees().await?;
        folders.push(project.clone());
        let places = folders.into_iter().map(|folder| Place {
            folder,
            below: true,
        });
        let places: Vec<Place> = places.collect();
        let others = self.repos().into_iter().filter(|other| other.id != repo.id);
        let others: Vec<PathBuf> = others.map(|other| PathBuf::from(other.path)).collect();
        let library = &self.boards.library;
        let allowed = self.allowed_agents();
        let mut talks = library.talks(&places, &others, &allowed).await?;
        let parent = project.parent().map(Path::to_path_buf);
        // A folder that is a project itself has its own board.
        let Some(folder) = parent.filter(|parent| !others.contains(parent)) else {
            *above = Above::default();
            return Ok(talks);
        };
        let product = count_repositories(&folder) <= PRODUCT_REPOSITORIES;
        let place = Place {
            folder,
            below: false,
        };
        let more = library.talks(&[place], &others, &allowed).await?;
        above.talks = more.len();
        above.used = above.wanted.unwrap_or(talks.is_empty() && product);
        if above.used {
            talks.extend(more);
        }
        Ok(talks)
    }

    fn board_file(&self, id: &str) -> Result<PathBuf> {
        // Also makes sure that the id is one of ours and not a path.
        let id = self.repo(id)?.id;
        Ok(self.home.data.join("boards").join(format!("{id}.json")))
    }

    fn load_board(&self, id: &str) -> Result<Board> {
        Ok(read_json(&self.board_file(id)?)?.unwrap_or_default())
    }

    fn change_board(
        &self,
        id: &str,
        change: impl FnOnce(&mut Board) -> Result<()>,
    ) -> Result<BoardView> {
        let file: &Path = &self.board_file(id)?;
        let project = PathBuf::from(self.repo(id)?.path);
        let _saving = lock(&self.boards.saving);
        let before: Board = read_json(file)?.unwrap_or_default();
        let mut board = before.clone();
        change(&mut board)?;
        if board != before {
            write_json(file, &board)?;
        }
        Ok(BoardView::new(&board, &project))
    }
}

fn count_repositories(folder: &Path) -> usize {
    let Ok(items) = std::fs::read_dir(folder) else {
        return 0;
    };
    let repositories = items
        .flatten()
        .filter(|item| item.path().join(".git").exists());
    repositories.count()
}

fn find_card<'a>(board: &'a mut Board, id: &str) -> Result<&'a mut Card> {
    let card = board.cards.iter_mut().find(|card| card.id == id);
    card.ok_or_else(|| EngineError::new("unknown_card", id))
}

fn check_words(title: &str, note: &str) -> Result<()> {
    let fits = !title.trim().is_empty()
        && title.chars().count() <= MAX_TITLE
        && note.chars().count() <= MAX_NOTE;
    fits.then_some(())
        .ok_or_else(|| EngineError::code("bad_request"))
}

fn since_1970() -> std::time::Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn now_seconds() -> i64 {
    since_1970().as_secs() as i64
}

fn now_nanos() -> u128 {
    since_1970().as_nanos()
}

pub(super) fn now() -> String {
    rfc3339(now_seconds())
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
        "required": ["overview", "cards"],
        "properties": {
            "overview": { "type": "string" },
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
