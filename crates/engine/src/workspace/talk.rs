//! Conversations for the board: finding them, reading one again, and going on
//! with it in the program it was held in.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::board::transcript::Said;
use owo_git_domain::board::trash::all_of;
use owo_git_domain::board::{Above, Agent, Card, Origin, Source, Talk};
use serde::Serialize;
use tokio::process::Command;

use super::Workspace;
use super::trees::Look;
use crate::error::{EngineError, Result};
use crate::hidden::hide;
use crate::talks::{self, Place};
use crate::true_path::real;

/// The app may have to start first.
const OPEN_TIMEOUT: Duration = Duration::from_secs(30);

/// Part of a conversation, for reading only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TalkPage {
    pub title: String,
    pub updated_at: String,
    pub messages: Vec<Said>,
    /// Place of the first message in the conversation, counted from zero. Pass
    /// it as `before` to read what was said earlier.
    pub first: usize,
    pub total: usize,
}

/// A card whose conversation is about the words of a search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mention {
    pub card: String,
    /// The words around the place.
    pub quote: String,
}

/// A folder with more repositories is a collection and not one product.
const PRODUCT_REPOSITORIES: usize = 4;

/// Only a parent without its own project can belong to a child's board.
pub(super) fn board_parent(project: &Path, others: &[PathBuf]) -> Option<PathBuf> {
    let parent = real(project).parent()?.to_owned();
    (!others.iter().any(|root| parent.starts_with(root))).then_some(parent)
}

impl Workspace {
    /// Agents whose conversations the user lets this program read.
    pub(super) fn allowed_agents(&self) -> Vec<Agent> {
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
    pub async fn talk_sources(&self) -> Result<Vec<talks::Source>> {
        self.boards.library.sources().await
    }

    /// The folders of a project in which its conversations are held, and the
    /// other projects.
    pub(super) async fn places_of(
        &self,
        id: &str,
        look: Look,
    ) -> Result<(Vec<Place>, Vec<PathBuf>)> {
        let repo = self.project(id)?;
        // Agents often work in further checkouts of the same repository.
        let folders = self.folders_of(id, look).await?;
        let others = self.other_roots(&repo.id);
        let places = folders
            .into_iter()
            .filter(|folder| !others.contains(&real(folder)))
            .map(|folder| Place {
                folder,
                below: true,
            });
        Ok((places.collect(), others))
    }

    /// The same, with the folder above if the board reads its conversations.
    pub(super) async fn all_places_of(
        &self,
        id: &str,
        above: &Above,
    ) -> Result<(Vec<Place>, Vec<PathBuf>)> {
        let (mut places, others) = self.places_of(id, Look::Whole).await?;
        let project = PathBuf::from(self.project(id)?.path);
        if let Some(folder) = board_parent(&project, &others).filter(|_| above.used) {
            places.push(Place {
                folder,
                below: false,
            });
        }
        Ok((places, others))
    }

    pub(super) async fn talks(&self, id: &str, look: Look, above: &mut Above) -> Result<Vec<Talk>> {
        let (places, others) = self.places_of(id, look).await?;
        let project = PathBuf::from(self.project(id)?.path);
        let library = &self.boards.library;
        let allowed = self.allowed_agents();
        let mut talks = library.talks(&places, &others, &allowed).await?;
        let Some(folder) = board_parent(&project, &others) else {
            *above = Above::default();
            return Ok(talks);
        };
        let product = count_repositories(&folder) <= PRODUCT_REPOSITORIES;
        let place = Place {
            folder,
            below: false,
        };
        let more = library.talks(&[place], &others, &allowed).await?;
        // A command alone is no reason for or against a folder.
        let real = |talks: &[Talk]| {
            talks
                .iter()
                .filter(|talk| !talk.requests.is_empty())
                .count()
        };
        above.talks = real(&more);
        above.used = above.wanted.unwrap_or(real(&talks) == 0 && product);
        if above.used {
            talks.extend(more);
        }
        Ok(talks)
    }

    /// Messages up to `before`, or the latest ones. Claude Code nests helper
    /// files under the conversation, while Codex uses ordinary thread files.
    pub async fn read_talk(
        &self,
        id: &str,
        agent: Agent,
        talk: &str,
        before: Option<usize>,
        limit: usize,
    ) -> Result<TalkPage> {
        let library = &self.boards.library;
        let enclosing = (agent == Agent::Claude)
            .then(|| talk.split_once(':'))
            .flatten();
        let own = enclosing.map_or(talk, |(file, _)| file);
        let mut known = self.find_talk(id, agent, own).await?;
        let mut messages = if enclosing.is_some() {
            let (title, said) = library.helper(agent, talk).await?;
            known.title = title;
            if let Some(last) = said.last() {
                known.updated_at.clone_from(&last.at);
            }
            said
        } else {
            library.transcript(&known).await?
        };
        let total = messages.len();
        let end = before.unwrap_or(total).min(total);
        let first = end.saturating_sub(limit);
        messages.truncate(end);
        messages.drain(..first);
        Ok(TalkPage {
            title: known.title,
            updated_at: known.updated_at,
            messages,
            first,
            total,
        })
    }

    /// Searches in everything that was said, on this computer only. Finds the
    /// cards that stand for a conversation, not what it left open: that is on a
    /// card of its own, and many of them would show the same words.
    pub async fn mentions(&self, id: &str, words: &[String]) -> Result<Vec<Mention>> {
        let wanted: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
        let mut board = self.load_board(id)?;
        // Only what the user lets this program read.
        let known = all_of(self.talks(id, Look::Whole, &mut board.above).await?);
        let shown = board.cards.iter().filter(|card| !board.is_covered(card));
        let shown: Vec<&Card> = shown
            .filter(|card| matches!(card.origin, Origin::Talk | Origin::Model))
            .collect();
        let of = |talk: &Talk| {
            let is_source = |source: &Source| source.agent == talk.agent && talk.is(&source.talk);
            let cards = shown.iter();
            cards
                .filter(|card| card.sources.iter().any(is_source))
                .map(|card| card.id.clone())
                .collect::<Vec<String>>()
        };
        let mut found: Vec<Mention> = Vec::new();
        for (talk, quote) in self.boards.library.search(&known, wanted).await? {
            for card in of(talk) {
                if !found.iter().any(|known| known.card == card) {
                    let quote = quote.clone();
                    found.push(Mention { card, quote });
                }
            }
        }
        tracing::info!(
            talks = known.len(),
            found = found.len(),
            "search in conversations"
        );
        Ok(found)
    }

    /// Only conversations about this project can be read, never any file. Any of
    /// its files leads to the whole conversation.
    async fn find_talk(&self, id: &str, agent: Agent, talk: &str) -> Result<Talk> {
        // Including the folder above, whether or not the board uses it.
        let mut above = Above {
            wanted: Some(true),
            ..Above::default()
        };
        let talks = all_of(self.talks(id, Look::Whole, &mut above).await?);
        let mut talks = talks.into_iter().filter(|known| known.agent == agent);
        talks
            .find(|known| known.is(talk))
            .ok_or_else(|| EngineError::new("unknown_talk", talk))
    }

    /// Opens a conversation of Claude Code in the Claude app.
    pub async fn open_talk(&self, id: &str, agent: Agent, talk: &str) -> Result<()> {
        if agent != Agent::Claude {
            return Err(EngineError::new("bad_request", "only Claude has an app"));
        }
        // It goes on where it was held last.
        let talk = &self.find_talk(id, agent, talk).await?.id;
        // Claude looks for conversations by the folder it is started in. A
        // work tree may be gone, and then the project is the best guess.
        let held = self.boards.library.folder(agent, talk)?;
        let project = PathBuf::from(self.project(id)?.path);
        let folder = if held.is_dir() { held } else { project };
        let mut command = Command::new(&self.claude);
        command
            .current_dir(folder)
            .args(["--desktop", "--resume", talk])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        hide(command.as_std_mut());
        let output = tokio::time::timeout(OPEN_TIMEOUT, command.output()).await;
        let output = output
            .map_err(|_| EngineError::new("claude_failed", "no answer"))?
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => EngineError::code("claude_not_found"),
                _ => EngineError::new("claude_failed", error.to_string()),
            })?;
        tracing::info!(exit = output.status.code(), "claude");
        if output.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(EngineError::new("claude_failed", said))
    }
}

/// The command line tool. A service started from the menu of the system may
/// not have the user's own folder in its `PATH`.
pub(super) fn locate_claude() -> PathBuf {
    if let Some(program) = std::env::var_os("OWO_GIT_AGENT_CLAUDE") {
        return PathBuf::from(program);
    }
    let name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let own = directories::BaseDirs::new().map(|folders| folders.home_dir().join(".local/bin"));
    std::env::split_paths(&paths)
        .chain(own)
        .map(|folder| folder.join(name))
        .find(|program| program.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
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
