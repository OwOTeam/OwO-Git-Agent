//! One question to the user, from the moment it is shown until it is settled:
//! for a request, and for a line that a hook holds.

use std::sync::Arc;

use owo_git_domain::hidden::revealed;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::requests::{Ending, Notice, notice, warnings};
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;

use super::super::proposals::{Carried, Hand, Proposal};
use super::super::terminals::random_id;
use super::super::{Workspace, lock};
use super::queue::{AROUND, Deadline, Decision, Waiting};
use super::words::{NOBODY, refusal};
use super::{RequestView, SHOWN};
use crate::error::{EngineError, Result};
use crate::speak::{Message, Words};

/// How it went on after the question.
pub(in crate::workspace) enum Settled {
    /// Nothing was done. The reason is for the agent.
    No(String),
    /// This program has carried it out.
    Ended { fine: bool, said: String },
    /// The agent may go on.
    Ready,
}

/// A question that is about to be asked.
pub(in crate::workspace) struct Question<'a> {
    pub visitor: &'a Visitor,
    pub repo: &'a RepoEntry,
    pub proposal: &'a Proposal,
    pub hand: Hand,
    /// What the user reads instead of the commands: the whole line around them.
    pub line: Option<String>,
    /// The line starts other programs, too.
    pub others: bool,
    /// Seconds.
    pub limit: u64,
}

impl Workspace {
    /// Asks the user, and does what they agree to. Others go on working in the
    /// meantime, so it may have to ask again.
    pub(in crate::workspace) async fn settle(
        self: &Arc<Self>,
        question: &Question<'_>,
    ) -> Result<Settled> {
        let Question {
            visitor,
            repo,
            proposal,
            hand,
            limit,
            ..
        } = question;
        let waiting = self.begin_request(question, Deadline::after(*limit))?;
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
            let seen = match self.show_proposal(&repo.id, proposal).await {
                Ok(seen) => seen,
                Err(error) => {
                    let Some(why) = error.what_is_kept() else {
                        noted.failed(*hand);
                        return Err(error);
                    };
                    noted.ending = Ending::NotPossible;
                    return Ok(Settled::No(format!("Nothing was done. {why}")));
                }
            };
            // Meanwhile the user may have paused all of them. That is about what
            // this program does for them, not about their own terminal.
            let is_paused = *hand == Hand::This && self.visits_paused();
            if is_paused || self.requests.is_closed() {
                noted.failed(*hand);
                return Err(self.gone());
            }
            self.tell_outside(&waiting.id, proposal.brief());
            let Some(decision) = waiting.ask(&seen, changed).await else {
                noted.ending = Ending::Expired;
                return Ok(Settled::No(NOBODY.to_owned()));
            };
            match decision {
                Decision::Agree => {}
                Decision::Withdrawn => {
                    noted.failed(*hand);
                    return Err(self.gone());
                }
                Decision::No { reason, never } => {
                    noted.ending = Ending::Refused;
                    return Ok(Settled::No(refusal(&reason, never)));
                }
            }
            // On its own: neither the agent nor the end of the service may stop
            // Git in the middle.
            let (workspace, project) = (Arc::clone(self), repo.id.clone());
            let (proposal, hand) = ((*proposal).clone(), *hand);
            let work = self.changes.spawn(async move {
                let carried = workspace
                    .carry_out_proposal(&project, &proposal, &seen, hand)
                    .await;
                let ending = match &carried {
                    Ok(Carried::Changed) => return carried,
                    Ok(Carried::Ready) => Ending::Allowed,
                    Ok(Carried::Ended { fine: true, .. }) => Ending::Done,
                    Err(error) if hand == Hand::Agent => match error.what_is_kept() {
                        // It would be lost, and no backup has it.
                        Some(_) => Ending::NotPossible,
                        None => Ending::Missed,
                    },
                    Ok(Carried::Ended { fine: false, .. }) | Err(_) => Ending::Failed,
                };
                workspace.settle_request(line, ending);
                carried
            });
            let carried = work.await;
            match carried.map_err(|error| EngineError::new("git_failed", error.to_string()))? {
                Ok(Carried::Changed) => changed = true,
                Ok(Carried::Ready) => return Ok(Settled::Ready),
                Ok(Carried::Ended { fine, said }) => return Ok(Settled::Ended { fine, said }),
                Err(error) => {
                    let why = error.what_is_kept().filter(|_| hand == Hand::Agent);
                    let why = why.ok_or(error)?;
                    return Ok(Settled::No(format!("Nothing was done. {why}")));
                }
            }
        }
    }

    /// Without a window, only the system can tell the user.
    fn tell_outside(self: &Arc<Self>, id: &str, kind: String) {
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
                waits.then(|| (view.name.clone(), view.project_name.clone()))
            });
            if let Some((name, project)) = found {
                let words = Words::new(workspace.language(), |language| {
                    let Notice { title, text } = notice(name.as_deref(), &project, &kind, language);
                    Message { title, text }
                });
                workspace.speaker().say(&words).await;
            }
        });
    }

    fn gone(&self) -> EngineError {
        let paused = self.visits_paused();
        EngineError::code(if paused { "agents_paused" } else { "cancelled" })
    }

    fn begin_request(&self, question: &Question<'_>, ends: Deadline) -> Result<Waiting<'_>> {
        let Question {
            visitor,
            repo,
            proposal,
            ..
        } = question;
        let id = random_id()?;
        let top = proposal.git().path();
        let is_main = top == std::path::Path::new(&repo.path);
        let tree = top.file_name().filter(|_| !is_main);
        let tree = tree.map(|name| revealed(&name.to_string_lossy()));
        let mut found = Vec::new();
        for step in proposal.steps() {
            for warning in warnings(step.operation, &step.wish.args) {
                if !found.contains(&warning) {
                    found.push(warning);
                }
            }
        }
        let view = RequestView {
            id: id.clone(),
            visit: 0,
            name: visitor.name.clone(),
            project: repo.id.clone(),
            project_name: repo.name.clone(),
            branch: None,
            tree,
            folder: Some(revealed(&proposal.place())).filter(|folder| !folder.is_empty()),
            operation: proposal.operation,
            command: match &question.line {
                Some(line) => line.clone(),
                None => proposal.written(),
            },
            held: question.hand == Hand::Agent,
            others: question.others,
            unseen: Vec::new(),
            warnings: found,
            rehearsal: None,
            round: 0,
            changed: false,
            working: false,
            ends: rfc3339(ends.wall),
        };
        self.requests.insert(view, &visitor.connection, ends)
    }
}

/// Says in the list how it ended, also if the agent has gone.
struct Noted<'a> {
    workspace: &'a Workspace,
    line: u64,
    ending: Ending,
}

impl Noted<'_> {
    /// Something here did not work. A line of an agent runs then.
    fn failed(&mut self, hand: Hand) {
        if hand == Hand::Agent {
            self.ending = Ending::Missed;
        }
    }
}

impl Drop for Noted<'_> {
    fn drop(&mut self) {
        self.workspace.settle_request(self.line, self.ending);
    }
}
