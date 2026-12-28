//! Requests of agents outside for a Git command (ADR-0042). They wait, only in
//! memory, until the user decides, nobody does in time, or the agent goes.

mod deciding;
mod queue;
mod reads;
mod words;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::git_command::Operation;
use owo_git_domain::git_folder::leads_there;
use owo_git_domain::hidden::revealed;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::redact::Masked;
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::requests::Warning;
use owo_git_domain::visits::Visitor;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::{Instant, timeout};

pub(super) use self::deciding::{Question, Settled};
use self::queue::Decision;
pub(super) use self::queue::{Deadline, Requests, ToolTime};
pub(super) use self::reads::{Access, TalkView};
pub use self::reads::{ReadAnswer, ReadDecision, ReadView, SharingLevel, SharingView};
pub(super) use self::words::CLOSING;
use self::words::{DONE, FAILED};
use super::proposals::{Hand, Proposal};
use super::tools::{Tool, list, text};
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::true_path::true_path;

pub const REQUEST: Tool = Tool {
    name: "request_git",
    about: "Asks the user to let this program carry out one Git command, such as a commit, a merge or a push. \
            They see beforehand what it will do. Waits for their answer, up to ten minutes. \
            Every command is asked about.",
    arguments: &[
        list(
            "args",
            "The words after `git`, one entry each, such as [\"commit\", \"-m\", \"fix: typo\"]",
        ),
        text(
            "inside",
            "Folder of the project in which it runs, such as `web` or `.` for the top. Paths begin there, and `.` \
             means all of it. Without this, it is the folder you were started in.",
            false,
        ),
    ],
};

const LONGEST_REASON: usize = 500;
/// A window asks again after this time, so that a lost connection is noticed.
const LOOK_AGAIN: Duration = Duration::from_secs(25);
/// Until a request can be answered.
const SHOWN: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Serialize)]
pub struct RequestsView {
    pub version: u64,
    pub requests: Vec<RequestView>,
    pub reads: Vec<ReadView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RequestView {
    pub id: String,
    /// Its line in the list of what agents did, which says how it ended.
    pub visit: u64,
    /// What the agent calls itself. Nobody has checked it.
    pub name: Option<String>,
    /// Id of the project.
    pub project: String,
    pub project_name: String,
    pub branch: Option<String>,
    /// Name of the work tree, if it is not the main folder.
    pub tree: Option<String>,
    /// Where in it the command runs, if not at the top.
    pub folder: Option<String>,
    /// The one that matters most, if there are several.
    pub operation: Operation,
    /// All of what the agent runs, if it does that itself.
    pub command: String,
    /// The agent runs it in its own terminal after a yes, and not this program.
    pub held: bool,
    /// The line starts other programs, too. Nobody knows what they do.
    pub others: bool,
    /// Only the shell knows in which folder a part of it runs. What is shown is
    /// about the place where the agent is.
    pub lost: bool,
    /// Commands of Git that come after what the rehearsal shows.
    pub unseen: Vec<String>,
    pub warnings: Vec<Warning>,
    /// `None` if the user does not want to see it.
    pub rehearsal: Option<Box<Rehearsal>>,
    pub trouble: Option<Trouble>,
    /// What the same line does in other projects or work trees. Whoever agrees,
    /// agrees to all of it.
    pub also: Vec<PartView>,
    /// Counts how often it was shown, from 1. An answer names what it is about.
    pub round: u32,
    /// The project changed after the user agreed, so this is another question.
    pub changed: bool,
    /// The user agreed, and it is being carried out.
    pub working: bool,
    pub ends: String,
}

/// Why there is no preview although there should be one. The user is asked all the
/// same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trouble {
    /// Name of the error.
    pub code: &'static str,
    /// In its own words.
    pub detail: String,
}

impl From<EngineError> for Trouble {
    fn from(error: EngineError) -> Self {
        // Git can repeat an address with a password in it.
        let detail = Masked::default().mask(&error.detail);
        Trouble {
            code: error.code,
            detail: revealed(&detail),
        }
    }
}

/// The same as in `RequestView`, for a further project.
#[derive(Debug, Clone, Serialize)]
pub struct PartView {
    pub project: String,
    pub project_name: String,
    pub branch: Option<String>,
    pub tree: Option<String>,
    pub folder: Option<String>,
    pub operation: Operation,
    /// Only its own commands, each on a line.
    pub command: String,
    pub unseen: Vec<String>,
    pub rehearsal: Option<Box<Rehearsal>>,
    pub trouble: Option<Trouble>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decided {
    Agree,
    No,
    /// And the agent may not ask again in this project.
    Never,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestAnswer {
    pub decision: Decided,
    pub round: u32,
    /// For the agent.
    #[serde(default)]
    pub reason: String,
}

impl Workspace {
    /// Waits for a change, but not for ever. `after` is the last known version.
    pub async fn requests(&self, after: Option<u64>) -> RequestsView {
        *lock(&self.requests.looked) = Some(Instant::now());
        let mut news = self.requests.news.subscribe();
        if after == Some(*news.borrow_and_update()) && !self.requests.is_closed() {
            let _ = timeout(LOOK_AGAIN, news.changed()).await;
        }
        let open = lock(&self.requests.open);
        let reads = lock(&self.requests.reads);
        let shown = open.iter().filter(|request| request.view.round > 0);
        RequestsView {
            version: *self.requests.news.borrow(),
            reads: reads.views(),
            requests: shown.map(|request| request.view.clone()).collect(),
        }
    }

    pub fn answer_request(&self, id: &str, answer: &RequestAnswer) -> Result<()> {
        let over = || self.requests.over(id);
        let agreed = answer.decision == Decided::Agree;
        let never = answer.decision == Decided::Never;
        let (project, name) = {
            let open = lock(&self.requests.open);
            let request = open.iter().find(|request| request.view.id == id);
            let request = request.ok_or_else(over)?;
            if request.answer.is_none() || request.ends.is_over() {
                return Err(over());
            }
            if agreed && request.view.round != answer.round {
                return Err(EngineError::code("git_outdated_view"));
            }
            if never && request.view.held {
                // In its own terminal, an agent can always run something.
                return Err(EngineError::new("bad_request", "decision"));
            }
            (request.view.project.clone(), request.view.name.clone())
        };
        if never {
            // Saved first. The next request may come at any moment.
            self.stop_asking(&project, name.as_deref())?;
        }
        let decision = if agreed {
            Decision::Agree
        } else {
            let reason = answer.reason.trim().chars().take(LONGEST_REASON).collect();
            Decision::No { reason, never }
        };
        self.requests.change(|open| {
            let request = open.iter_mut().find(|request| request.view.id == id);
            let request = request.filter(|request| !agreed || request.view.round == answer.round);
            let request = request.ok_or_else(over)?;
            let sender = request.answer.take().ok_or_else(over)?;
            request.view.working = agreed;
            sender.send(decision).map_err(|_| over())?;
            if agreed {
                self.requests.note_agreed(id);
            }
            if never {
                // The same agent may wait with something else as well.
                let same = open
                    .iter_mut()
                    .filter(|other| other.view.project == project && other.view.name == name)
                    .filter(|other| !other.view.held);
                for other in same.filter_map(|other| other.answer.take()) {
                    let _ = other.send(Decision::No {
                        reason: String::new(),
                        never,
                    });
                }
            }
            Ok(())
        })
    }

    /// Before the service stops. Nobody will answer any more.
    pub fn close_requests(&self) {
        self.requests.close();
    }

    /// Asks the user, and carries it out if they agree. The answer is for the
    /// agent.
    pub(super) async fn request_git(
        self: &Arc<Self>,
        visitor: &Visitor,
        repo: &RepoEntry,
        (git, folder): (Git, &Path),
        input: &Value,
        time: &ToolTime,
    ) -> Result<String> {
        let words = serde_json::from_value(input["args"].clone());
        let mut args: Vec<String> = words.map_err(|_| EngineError::new("bad_request", "args"))?;
        // Some models repeat the name of the program.
        if args.first().is_some_and(|word| word == "git") {
            args.remove(0);
        }
        let folder = place(&git, folder, input["inside"].as_str())?;
        let proposal = match Proposal::read(git, folder, args).await? {
            Ok(proposal) => proposal,
            Err(why) => {
                self.note_request(visitor, repo, None);
                return Ok(format!("Nothing was done. {why}"));
            }
        };
        let ends = time.deadline(self, visitor).await;
        if ends.is_over() {
            return Ok(words::NOBODY.to_owned());
        }
        let question = Question {
            visitor,
            parts: &[(repo.clone(), proposal)],
            hand: Hand::This,
            line: None,
            others: false,
            lost: false,
            ends,
        };
        Ok(match self.settle(&question).await? {
            Settled::No(why) => why,
            Settled::Ended { fine, said } => {
                format!("{}\n{said}", if fine { DONE } else { FAILED })
            }
            Settled::Ready => DONE.to_owned(),
        })
    }
}

/// The folder in which a command runs: what the agent says, or else where it was
/// started. Never outside of its work tree.
fn place(git: &Git, started: &Path, inside: Option<&str>) -> Result<PathBuf> {
    let bad = || EngineError::new("bad_request", "inside");
    let top = true_path(git.path())?;
    let folder = inside.map_or_else(|| started.to_owned(), |inside| git.path().join(inside));
    let real = true_path(folder).ok().filter(|real| real.is_dir());
    let within = real
        .as_deref()
        .and_then(|real| real.strip_prefix(&top).ok());
    match within {
        Some(within) if !leads_there(&within.to_string_lossy()) => Ok(git.path().join(within)),
        // It was started in a folder that is gone by now.
        _ if inside.is_none() => Ok(git.path().to_owned()),
        _ => Err(bad()),
    }
}
