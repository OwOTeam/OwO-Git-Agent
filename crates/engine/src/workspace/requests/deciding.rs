//! One question to the user, from the moment it is shown until it is settled:
//! for a request, and for a line that a hook holds.

use std::sync::Arc;

use owo_git_domain::git_command::Operation;
use owo_git_domain::hidden::revealed;
use owo_git_domain::hold::weightiest;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::requests::{Ending, Notice, notice, warnings};
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;

use super::super::plans::PROGRAMS;
use super::super::proposals::{Carried, Hand, Proposal, Seen};
use super::super::terminals::random_id;
use super::super::{Workspace, lock};
use super::queue::{AROUND, Deadline, Decision, Waiting};
use super::words::{CLOSING, NOBODY, refusal, unsaved};
use super::{PartView, RequestView, SHOWN, Trouble};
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
    /// What happens in which project. There is at least one, and more only if a
    /// line of an agent is about several folders.
    pub parts: &'a [Part],
    pub hand: Hand,
    /// What the user reads instead of the commands: the whole line around them.
    pub line: Option<String>,
    /// The line starts other programs, too.
    pub others: bool,
    /// Nobody knows in which folder a part of it runs.
    pub lost: bool,
    pub ends: Deadline,
}

pub(in crate::workspace) type Part = (RepoEntry, Proposal);

/// The one the question is about: a push matters most, wherever it is.
fn main_part(parts: &[Part]) -> Result<(&Part, Operation)> {
    let operations: Vec<Operation> = parts
        .iter()
        .map(|(_, proposal)| proposal.operation)
        .collect();
    let first = parts.first();
    let first = first.ok_or_else(|| EngineError::new("bad_request", "args"))?;
    Ok((first, weightiest(&operations)))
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
            parts,
            hand,
            ..
        } = question;
        let ((repo, _), operation) = main_part(parts)?;
        let mut brief = parts.iter().map(|(_, proposal)| proposal);
        let brief = brief.rfind(|proposal| proposal.operation == operation);
        let brief = brief.map(Proposal::brief).unwrap_or_default();
        let waiting = self.begin_request(question)?;
        let line = self.note_request(visitor, repo, Some(operation));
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
            let seen = tokio::select! {
                seen = self.show_parts(parts, *hand) => seen,
                () = self.requests.closed() => return self.gone(*hand),
            };
            let seen = match seen {
                Ok(seen) => seen,
                Err(error) => {
                    let why = error.what_is_kept().ok_or(error)?;
                    noted.ending = Ending::NotPossible;
                    return Ok(Settled::No(format!("Nothing was done. {why}")));
                }
            };
            // Meanwhile the user may have paused all of them. That is about what
            // this program does for them, not about their own terminal.
            let is_paused = *hand == Hand::This && self.visits_paused();
            if is_paused || self.requests.is_closed() {
                return self.gone(*hand);
            }
            self.tell_outside(&waiting.id, Some(brief.clone()));
            let Some(decision) = waiting.ask(&seen, changed).await else {
                noted.ending = Ending::Expired;
                return Ok(Settled::No(NOBODY.to_owned()));
            };
            match decision {
                Decision::Agree => {}
                Decision::Withdrawn => return self.gone(*hand),
                Decision::No { reason, never } => {
                    noted.ending = Ending::Refused;
                    return Ok(Settled::No(refusal(&reason, never)));
                }
            }
            // On its own: neither the agent nor the end of the service may stop
            // Git in the middle.
            let (workspace, parts, hand) = (Arc::clone(self), parts.to_vec(), *hand);
            let work = self.changes.spawn(async move {
                let carried = workspace.carry_out_parts(&parts, &seen, hand).await;
                let ending = match &carried {
                    Ok(Carried::Changed) => return carried,
                    Ok(Carried::Ready) => Ending::Allowed,
                    Ok(Carried::Ended { fine: true, .. }) => Ending::Done,
                    // It would be lost, and no backup has it.
                    Err(error) if hand == Hand::Agent && error.what_is_kept().is_some() => {
                        Ending::NotPossible
                    }
                    Err(error) if hand == Hand::Agent => {
                        workspace.explain_request(line, reason(error));
                        Ending::Unsaved
                    }
                    Ok(Carried::Ended { fine: false, .. }) | Err(_) => Ending::Failed,
                };
                workspace.settle_request(line, ending);
                carried
            });
            let carried = work.await;
            let carried = carried.unwrap_or_else(|error| {
                if hand == Hand::Agent {
                    noted.ending = Ending::Unsaved;
                }
                Err(EngineError::broken("git_failed", &error))
            });
            match carried {
                Ok(Carried::Changed) => changed = true,
                Ok(Carried::Ready) => return Ok(Settled::Ready),
                Ok(Carried::Ended { fine, said }) => return Ok(Settled::Ended { fine, said }),
                Err(error) if hand == Hand::This => return Err(error),
                Err(error) => {
                    return Ok(Settled::No(match error.what_is_kept() {
                        Some(why) => format!("Nothing was done. {why}"),
                        None => unsaved(&reason(&error)),
                    }));
                }
            }
        }
    }

    async fn show_parts(&self, parts: &[Part], hand: Hand) -> Result<Vec<Seen>> {
        let mut seen = Vec::new();
        for (repo, proposal) in parts {
            seen.push(self.show_proposal(&repo.id, proposal, hand).await?);
        }
        Ok(seen)
    }

    /// The agent goes on only after the last one is ready.
    async fn carry_out_parts(&self, parts: &[Part], seen: &[Seen], hand: Hand) -> Result<Carried> {
        let mut last = Carried::Ready;
        for ((repo, proposal), seen) in parts.iter().zip(seen) {
            last = self
                .carry_out_proposal(&repo.id, proposal, seen, hand)
                .await?;
            if matches!(last, Carried::Changed) {
                break;
            }
        }
        Ok(last)
    }

    /// Without a window, only the system can tell the user.
    pub(super) fn tell_outside(self: &Arc<Self>, id: &str, kind: Option<String>) {
        let Some(patience) = self.speaker().patience() else {
            return;
        };
        let (workspace, id) = (Arc::clone(self), id.to_owned());
        tokio::spawn(async move {
            tokio::time::sleep(patience.clamp(SHOWN, AROUND)).await;
            if workspace.requests.is_watched() {
                return;
            }
            let found = if kind.is_none() {
                lock(&workspace.requests.reads).who(&id)
            } else {
                lock(&workspace.requests.open).iter().find_map(|open| {
                    let view = &open.view;
                    let waits = view.id == id && open.answer.is_some();
                    waits.then(|| (view.name.clone(), view.project_name.clone()))
                })
            };
            if let Some((name, project)) = found {
                // A self-reported title must never reach the lock screen or argv.
                let known = PROGRAMS
                    .into_iter()
                    .map(|program| program.name())
                    .find(|label| Some(*label) == name.as_deref());
                let words = Words::new(workspace.language(), |language| {
                    let Notice { title, text } = notice(
                        known,
                        &project,
                        kind.as_deref().unwrap_or_default(),
                        language,
                    );
                    let text = if kind.is_some() {
                        text
                    } else {
                        project.clone()
                    };
                    Message { title, text }
                });
                workspace.speaker().say(&words).await;
            }
        });
    }

    /// Nobody can decide any more. The line of an agent does not run without that.
    fn gone(&self, hand: Hand) -> Result<Settled> {
        if hand == Hand::Agent {
            return Ok(Settled::No(CLOSING.to_owned()));
        }
        let paused = self.visits_paused();
        Err(EngineError::code(if paused {
            "agents_paused"
        } else {
            "cancelled"
        }))
    }

    fn begin_request(&self, question: &Question<'_>) -> Result<Waiting<'_>> {
        let Question { visitor, parts, .. } = question;
        let ends = question.ends;
        let id = random_id()?;
        let (_, operation) = main_part(parts)?;
        let steps = parts.iter().flat_map(|(_, proposal)| proposal.steps());
        let mut found = Vec::new();
        for step in steps {
            for warning in warnings(step.operation, &step.wish.args) {
                if !found.contains(&warning) {
                    found.push(warning);
                }
            }
        }
        let mut places = parts.iter().map(part_view);
        let first = places.next();
        let first = first.ok_or_else(|| EngineError::new("bad_request", "args"))?;
        let view = RequestView {
            id: id.clone(),
            visit: 0,
            name: visitor.name.clone(),
            project: first.project,
            project_name: first.project_name,
            branch: None,
            tree: first.tree,
            folder: first.folder,
            operation,
            command: question.line.clone().unwrap_or(first.command),
            held: question.hand == Hand::Agent,
            others: question.others,
            lost: question.lost,
            unseen: Vec::new(),
            warnings: found,
            rehearsal: None,
            trouble: None,
            also: places.collect(),
            round: 0,
            changed: false,
            working: false,
            ends: rfc3339(ends.wall),
        };
        self.requests.insert(view, &visitor.connection, ends)
    }
}

/// For the agent and for the user.
fn reason(error: &EngineError) -> String {
    let Trouble { code, detail } = error.clone().into();
    if detail.is_empty() {
        return code.to_owned();
    }
    format!("{code}: {detail}")
}

fn part_view((repo, proposal): &Part) -> PartView {
    let top = proposal.git().path();
    let is_main = top == std::path::Path::new(&repo.path);
    let tree = top.file_name().filter(|_| !is_main);
    PartView {
        project: repo.id.clone(),
        project_name: repo.name.clone(),
        branch: None,
        tree: tree.map(|name| revealed(&name.to_string_lossy())),
        folder: Some(revealed(&proposal.place())).filter(|folder| !folder.is_empty()),
        operation: proposal.operation,
        command: proposal.written(),
        unseen: Vec::new(),
        rehearsal: None,
        trouble: None,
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
