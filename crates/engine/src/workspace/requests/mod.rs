//! Requests of agents outside for a Git command (ADR-0042). They wait, only in
//! memory, until the user decides, nobody does in time, or the agent goes.

mod queue;
mod words;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::git_command::Operation;
use owo_git_domain::git_folder::leads_there;
use owo_git_domain::hidden::revealed;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::requests::{Ending, Notice, Warning, notice, warnings};
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::{Instant, timeout};

pub(super) use self::queue::Requests;
use self::queue::{AROUND, Deadline, Decision, Waiting};
use self::words::{DONE, FAILED, NOBODY, refusal};
use super::proposals::{Carried, Proposal};
use super::terminals::random_id;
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
    pub operation: Operation,
    pub command: String,
    pub warnings: Vec<Warning>,
    /// `None` if the user does not want to see it.
    pub rehearsal: Option<Box<Rehearsal>>,
    /// Counts how often it was shown, from 1. An answer names what it is about.
    pub round: u32,
    /// The project changed after the user agreed, so this is another question.
    pub changed: bool,
    /// The user agreed, and it is being carried out.
    pub working: bool,
    pub ends: String,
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
        let shown = open.iter().filter(|request| request.view.round > 0);
        RequestsView {
            version: *self.requests.news.borrow(),
            requests: shown.map(|request| request.view.clone()).collect(),
        }
    }

    pub fn answer_request(&self, id: &str, answer: &RequestAnswer) -> Result<()> {
        let over = || self.requests.over(id);
        let agreed = answer.decision == Decided::Agree;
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
            (request.view.project.clone(), request.view.name.clone())
        };
        let never = answer.decision == Decided::Never;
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
                    .filter(|other| other.view.project == project && other.view.name == name);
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
    ) -> Result<String> {
        let words = serde_json::from_value(input["args"].clone());
        let mut args: Vec<String> = words.map_err(|_| EngineError::new("bad_request", "args"))?;
        // Some models repeat the name of the program.
        if args.first().is_some_and(|word| word == "git") {
            args.remove(0);
        }
        let tree = (git.path() != Path::new(&repo.path))
            .then(|| {
                git.path()
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .flatten();
        let folder = place(&git, folder, input["inside"].as_str())?;
        let proposal = match Proposal::read(git, folder, args).await? {
            Ok(proposal) => proposal,
            Err(why) => {
                self.note_request(visitor, repo, None);
                return Ok(format!("Nothing was done. {why}"));
            }
        };
        let limit = self.patience_with(visitor).await;
        let waiting = self.begin_request(visitor, repo, &proposal, tree, limit)?;
        let line = self.note_request(visitor, repo, Some(proposal.operation));
        self.requests.change(|open| {
            let own = open.iter_mut().find(|open| open.view.id == waiting.id);
            own.map(|request| request.view.visit = line)
        });
        let mut noted = Noted {
            workspace: self,
            line,
            ending: Ending::Withdrawn,
        };
        let mut changed = false;
        loop {
            let seen = match self.show_proposal(&repo.id, &proposal).await {
                Ok(seen) => seen,
                Err(error) => {
                    let why = error.what_is_kept().ok_or(error)?;
                    noted.ending = Ending::NotPossible;
                    return Ok(format!("Nothing was done. {why}"));
                }
            };
            // Meanwhile the user may have paused all of them.
            if self.visits_paused() || self.requests.is_closed() {
                return Err(self.gone());
            }
            self.tell_outside(&waiting.id);
            let decision = match waiting.ask(&seen, changed).await {
                Some(decision) => decision,
                None => {
                    noted.ending = Ending::Expired;
                    return Ok(NOBODY.to_owned());
                }
            };
            match decision {
                Decision::Agree => {}
                Decision::Withdrawn => return Err(self.gone()),
                Decision::No { reason, never } => {
                    noted.ending = Ending::Refused;
                    return Ok(refusal(&reason, never));
                }
            }
            // On its own: neither the agent nor the end of the service may stop
            // Git in the middle.
            let (workspace, project) = (Arc::clone(self), repo.id.clone());
            let proposal = proposal.clone();
            let work = self.changes.spawn(async move {
                let carried = workspace
                    .carry_out_proposal(&project, &proposal, &seen)
                    .await;
                let ending = match &carried {
                    Ok(Carried::Changed) => return carried,
                    Ok(Carried::Ended { fine: true, .. }) => Ending::Done,
                    Ok(Carried::Ended { fine: false, .. }) | Err(_) => Ending::Failed,
                };
                workspace.settle_request(line, ending);
                carried
            });
            let carried = work.await;
            match carried.map_err(|error| EngineError::new("git_failed", error.to_string()))?? {
                Carried::Changed => changed = true,
                Carried::Ended { fine, said } => {
                    let start = if fine { DONE } else { FAILED };
                    return Ok(format!("{start}\n{said}"));
                }
            }
        }
    }

    /// Without a window, only the system can tell the user.
    fn tell_outside(self: &Arc<Self>, id: &str) {
        let Some(patience) = self.speaker().patience() else {
            return;
        };
        let (workspace, id) = (Arc::clone(self), id.to_owned());
        tokio::spawn(async move {
            tokio::time::sleep(patience.clamp(SHOWN, AROUND)).await;
            if workspace.requests.is_watched() {
                return;
            }
            let found = lock(&workspace.requests.open).iter().find_map(|open| {
                let view = &open.view;
                let waits = view.id == id && open.answer.is_some();
                waits.then(|| {
                    (
                        view.name.clone(),
                        view.project_name.clone(),
                        view.command.clone(),
                    )
                })
            });
            if let Some((name, project, command)) = found {
                let name = name.as_deref();
                let Notice { title, text } = notice(name, &project, &command, workspace.language());
                workspace.speaker().say(&title, &text).await;
            }
        });
    }

    fn gone(&self) -> EngineError {
        let paused = self.visits_paused();
        EngineError::code(if paused { "agents_paused" } else { "cancelled" })
    }

    fn begin_request(
        &self,
        visitor: &Visitor,
        repo: &RepoEntry,
        proposal: &Proposal,
        tree: Option<String>,
        limit: u64,
    ) -> Result<Waiting<'_>> {
        let ends = Deadline::after(limit);
        let id = random_id()?;
        let view = RequestView {
            id: id.clone(),
            visit: 0,
            name: visitor.name.clone(),
            project: repo.id.clone(),
            project_name: repo.name.clone(),
            branch: None,
            tree: tree.map(|tree| revealed(&tree)),
            folder: Some(revealed(&proposal.place())).filter(|folder| !folder.is_empty()),
            operation: proposal.operation,
            command: proposal.written(),
            warnings: warnings(proposal.operation, proposal.args()),
            rehearsal: None,
            round: 0,
            changed: false,
            working: false,
            ends: rfc3339(ends.wall),
        };
        self.requests.insert(view, &visitor.connection, ends)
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

/// Says in the list how it ended, also if the agent has gone.
struct Noted<'a> {
    workspace: &'a Workspace,
    line: u64,
    ending: Ending,
}

impl Drop for Noted<'_> {
    fn drop(&mut self) {
        self.workspace.settle_request(self.line, self.ending);
    }
}
