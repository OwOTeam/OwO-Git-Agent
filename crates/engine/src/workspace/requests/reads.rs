//! Permission to send code to a cloud model. The project is the unit of
//! consent. Each call still has its own lifetime, even on the same connection.

mod sharing;
pub use sharing::SharingView;
use sharing::{Access, DENIED, Sharing, TalkView};
use std::collections::HashMap;
use std::sync::Arc;

use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use super::super::terminals::random_id;
use super::queue::{Deadline, ToolTime};
use super::{Requests, Workspace, lock};
use crate::error::{EngineError, Result};

const HOUR: u64 = 3600;
const EXPIRED: &str = "request_over";
const REFUSED: &str = "ai_consent_needed";

#[derive(Debug, Clone, Serialize)]
pub struct ReadView {
    pub id: String,
    pub project: String,
    pub project_name: String,
    pub agents: Vec<Option<String>>,
    pub ends: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub talk: Option<TalkView>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadDecision {
    Allow,
    LocalOnly,
    Once,
    Project,
    No,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadAnswer {
    pub decision: ReadDecision,
}

#[derive(Default)]
pub(super) struct Reads {
    open: Vec<Reading>,
    sharing: Sharing,
    // Same identity as for "never" on Git requests, even after reconnecting.
    quiet: HashMap<(String, Option<String>), Deadline>,
    next: u64,
}

struct Reading {
    id: String,
    project: String,
    name: String,
    talk: Option<TalkView>,
    readers: Vec<Reader>,
}

impl Reading {
    // All readers answer the same question. A shorter wait counts only
    // while that caller is still connected.
    fn ends(&self) -> Deadline {
        self.readers
            .iter()
            .map(|r| r.ends)
            .reduce(Deadline::earlier)
            .unwrap_or_else(|| Deadline::after(0))
    }
}

struct Reader {
    ends: Deadline,
    number: u64,
    name: Option<String>,
    access: Option<Arc<Access>>,
    answer: oneshot::Sender<Option<&'static str>>,
}

impl Reads {
    pub fn views(&self) -> Vec<ReadView> {
        self.open
            .iter()
            .map(|one| {
                let mut agents = Vec::new();
                for reader in &one.readers {
                    if !agents.contains(&reader.name) {
                        agents.push(reader.name.clone());
                    }
                }
                ReadView {
                    id: one.id.clone(),
                    project: one.project.clone(),
                    project_name: one.name.clone(),
                    agents,
                    talk: one.talk.clone(),
                    ends: rfc3339(one.ends().wall),
                }
            })
            .collect()
    }

    pub fn who(&self, id: &str) -> Option<(Option<String>, String)> {
        let one = self.open.iter().find(|one| one.id == id)?;
        Some((one.readers.first()?.name.clone(), one.name.clone()))
    }

    fn finish(&mut self, at: usize, refused: Option<&'static str>) {
        let one = self.open.remove(at);
        for reader in one.readers {
            if one.talk.is_some() && matches!(refused, Some(DENIED | EXPIRED)) {
                self.sharing
                    .quiet
                    .insert((one.project.clone(), reader.name), Deadline::after(HOUR));
            } else if matches!(refused, Some(REFUSED | EXPIRED)) {
                self.quiet
                    .insert((one.project.clone(), reader.name), Deadline::after(HOUR));
            }
            let _ = reader.answer.send(refused);
        }
    }

    fn forget(&mut self) {
        self.sharing.forget();
        self.quiet.retain(|_, until| !until.is_over());
    }
}

impl Requests {
    fn changed_reads(&self) {
        self.news.send_modify(|version| *version += 1);
    }

    pub(super) fn withdraw_reads(&self, why: &'static str) {
        let mut reads = lock(&self.reads);
        reads.stop_sharing(|_| true, why);
        while !reads.open.is_empty() {
            reads.finish(0, Some(why));
        }
        self.changed_reads();
    }

    pub(in crate::workspace) fn forget_refusals(&self) {
        lock(&self.reads).forget();
    }

    fn expire_read(&self, id: &str) {
        let mut reads = lock(&self.reads);
        if let Some(at) = reads.open.iter().position(|one| one.id == id) {
            reads.finish(at, Some(EXPIRED));
            self.changed_reads();
        }
    }
}

/// Dropping an MCP call withdraws just its share of the question.
struct Waiting<'a> {
    requests: &'a Requests,
    id: String,
    number: u64,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut reads = lock(&self.requests.reads);
        if let Some(at) = reads.open.iter().position(|one| one.id == self.id) {
            let one = &mut reads.open[at];
            one.readers.retain(|reader| reader.number != self.number);
            if one.readers.is_empty() {
                reads.open.remove(at);
            }
            self.requests.changed_reads();
        }
    }
}

impl Workspace {
    /// The order is always reads, then registry. Checking Ask and publishing
    /// the question must be one step with respect to a change in Settings.
    pub(in crate::workspace) async fn ask_to_read(
        self: &Arc<Self>,
        project: &str,
        visitor: &Visitor,
        time: &ToolTime,
    ) -> Option<&'static str> {
        self.wait_to_read(project, visitor, time, None, None).await
    }

    async fn wait_to_read(
        self: &Arc<Self>,
        project: &str,
        visitor: &Visitor,
        time: &ToolTime,
        access: Option<&Arc<Access>>,
        talk: Option<TalkView>,
    ) -> Option<&'static str> {
        let deadline = time.deadline(self, visitor).await;
        let (sender, answer) = oneshot::channel();
        let waiting = {
            let mut reads = lock(&self.requests.reads);
            if self.visits_paused() {
                return Some("agents_paused");
            }
            if self.requests.is_closed() {
                return Some("cancelled");
            }
            let Ok(repo) = lock(&self.registry).get(project) else {
                return Some("unknown_project");
            };
            if repo.ai_policy == AiPolicy::LocalOnly {
                return Some("ai_local_only");
            }
            if let Some(access) = access
                && let Some(code) = access.refusal(self)
            {
                return Some(code);
            }
            reads.forget();
            let key = (repo.id.clone(), visitor.name.clone());
            let (quiet, denied) = if talk.is_some() {
                if repo.ai_policy != AiPolicy::Allow {
                    return Some(REFUSED);
                }
                if access.is_some_and(|a| reads.sharing.allows(a)) {
                    return None;
                }
                (&mut reads.sharing.quiet, DENIED)
            } else if repo.ai_policy == AiPolicy::Allow {
                return None;
            } else {
                (&mut reads.quiet, REFUSED)
            };
            if quiet.contains_key(&key) {
                return Some(denied);
            }
            if deadline.is_over() {
                quiet.insert(key, Deadline::after(HOUR));
                return Some(EXPIRED);
            }
            reads.next += 1;
            let number = reads.next;
            let same = |one: &Reading| {
                one.project == project
                    && match (&one.talk, &talk) {
                        (None, None) => true,
                        (Some(_), Some(_)) => one
                            .readers
                            .first()
                            .and_then(|r| r.access.as_ref())
                            .zip(access)
                            .is_some_and(|(a, b)| !visitor.connection.is_empty() && a.key == b.key),
                        _ => false,
                    }
            };
            let at = match reads.open.iter().position(same) {
                Some(at) => at,
                None => {
                    let Ok(id) = random_id() else {
                        return Some(REFUSED);
                    };
                    self.tell_outside(&id, None);
                    reads.open.push(Reading {
                        id,
                        project: repo.id,
                        name: repo.name,
                        talk,
                        readers: Vec::new(),
                    });
                    reads.open.len() - 1
                }
            };
            let one = &mut reads.open[at];
            one.readers.push(Reader {
                ends: deadline,
                number,
                name: visitor.name.clone(),
                access: access.cloned(),
                answer: sender,
            });
            let id = one.id.clone();
            if one.ends().is_over() {
                reads.finish(at, Some(EXPIRED));
            }
            self.requests.changed_reads();
            Waiting {
                requests: &self.requests,
                id,
                number,
            }
        };
        deadline
            .wait(answer, || self.requests.expire_read(&waiting.id))
            .await
            .unwrap_or(Some(REFUSED))
    }

    /// The authenticated page names a live question, never a project of its
    /// choice. Only the policy changes, even when another window has edited it.
    pub fn answer_read(&self, id: &str, decision: ReadDecision) -> Result<()> {
        let over = || EngineError::code("request_over");
        let mut reads = lock(&self.requests.reads);
        let at = reads
            .open
            .iter()
            .position(|one| one.id == id)
            .ok_or_else(over)?;
        let one = &reads.open[at];
        if one.ends().is_over() || self.visits_paused() || self.requests.is_closed() {
            return Err(over());
        }
        if one.talk.is_some() {
            self.answer_sharing(&mut reads, at, decision)?;
            self.requests.changed_reads();
            return Ok(());
        }
        let refused = match decision {
            ReadDecision::Once | ReadDecision::Project => {
                return Err(EngineError::code("bad_request"));
            }
            ReadDecision::No => Some(REFUSED),
            ReadDecision::Allow | ReadDecision::LocalOnly => {
                let mut registry = lock(&self.registry);
                let mut repo = registry.get(&one.project)?;
                if repo.ai_policy != AiPolicy::Ask {
                    return Err(over());
                }
                let local = matches!(decision, ReadDecision::LocalOnly);
                repo.ai_policy = if local {
                    AiPolicy::LocalOnly
                } else {
                    AiPolicy::Allow
                };
                registry.update(repo)?;
                local.then_some("ai_local_only")
            }
        };
        reads.finish(at, refused);
        self.requests.changed_reads();
        Ok(())
    }

    pub(in crate::workspace) fn update_listed(&self, entry: RepoEntry) -> Result<RepoEntry> {
        let mut reads = lock(&self.requests.reads);
        let was_allowed = lock(&self.registry).get(&entry.id)?.ai_policy == AiPolicy::Allow;
        let saved = lock(&self.registry).update(entry)?;
        if saved.ai_policy == AiPolicy::LocalOnly || was_allowed && saved.ai_policy == AiPolicy::Ask
        {
            let why = if saved.ai_policy == AiPolicy::LocalOnly {
                "ai_local_only"
            } else {
                REFUSED
            };
            reads.stop_sharing(|key| key.project == saved.id, why);
        }
        for at in (0..reads.open.len()).rev() {
            let one = &mut reads.open[at];
            if one.project != saved.id {
                continue;
            }
            if one.ends().is_over() {
                reads.finish(at, Some(EXPIRED));
            } else if one.talk.is_some() || saved.ai_policy == AiPolicy::Ask {
                one.name.clone_from(&saved.name);
            } else {
                reads.finish(
                    at,
                    (saved.ai_policy == AiPolicy::LocalOnly).then_some("ai_local_only"),
                );
            }
        }
        self.requests.changed_reads();
        Ok(saved)
    }

    pub(in crate::workspace) fn remove_listed(&self, id: &str) -> Result<RepoEntry> {
        let mut reads = lock(&self.requests.reads);
        reads.sharing.save(self, Some(id), false)?;
        let removed = lock(&self.registry).remove(id)?;
        reads.stop_sharing(|key| key.project == id, "unknown_project");
        if let Some(at) = reads.open.iter().position(|one| one.project == id) {
            reads.finish(at, Some("unknown_project"));
        }
        self.requests.changed_reads();
        Ok(removed)
    }
}

#[cfg(test)]
mod tests;
