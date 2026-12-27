//! Permission to send code to a cloud model. The project is the unit of
//! consent. Each call still has its own lifetime, even on the same connection.

use std::collections::HashMap;
use std::sync::Arc;

use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::requests::WANTED_LIMIT;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::Visitor;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use super::super::terminals::random_id;
use super::queue::Deadline;
use super::{Requests, Workspace, lock};
use crate::error::{EngineError, Result};

const HOUR: u64 = 3600;
const REFUSED: &str = "ai_consent_needed";

#[derive(Debug, Clone, Serialize)]
pub struct ReadView {
    pub id: String,
    pub project: String,
    pub project_name: String,
    pub agents: Vec<Option<String>>,
    pub ends: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadDecision {
    Allow,
    LocalOnly,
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
    // Same identity as for "never" on Git requests, even after reconnecting.
    quiet: HashMap<(String, Option<String>), Deadline>,
    next: u64,
}

struct Reading {
    id: String,
    project: String,
    name: String,
    readers: Vec<Reader>,
    ends: Deadline,
}

struct Reader {
    number: u64,
    name: Option<String>,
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
                    ends: rfc3339(one.ends.wall),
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
            if refused == Some(REFUSED) {
                self.quiet
                    .insert((one.project.clone(), reader.name), Deadline::after(HOUR));
            }
            let _ = reader.answer.send(refused);
        }
    }

    fn forget(&mut self) {
        self.quiet.retain(|_, until| !until.is_over());
    }
}

impl Requests {
    fn changed_reads(&self) {
        self.news.send_modify(|version| *version += 1);
    }

    pub(super) fn withdraw_reads(&self, why: &'static str) {
        let mut reads = lock(&self.reads);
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
            reads.finish(at, Some(REFUSED));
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
    ) -> Option<&'static str> {
        let (sender, answer) = oneshot::channel();
        let (waiting, ends) = {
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
            match repo.ai_policy {
                AiPolicy::Allow => return None,
                AiPolicy::LocalOnly => return Some("ai_local_only"),
                AiPolicy::Ask => {}
            }
            reads.forget();
            if reads
                .quiet
                .contains_key(&(repo.id.clone(), visitor.name.clone()))
            {
                return Some(REFUSED);
            }
            reads.next += 1;
            let number = reads.next;
            let at = match reads.open.iter().position(|one| one.project == project) {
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
                        readers: Vec::new(),
                        ends: Deadline::after(WANTED_LIMIT),
                    });
                    reads.open.len() - 1
                }
            };
            let one = &mut reads.open[at];
            one.readers.push(Reader {
                number,
                name: visitor.name.clone(),
                answer: sender,
            });
            self.requests.changed_reads();
            (
                Waiting {
                    requests: &self.requests,
                    id: one.id.clone(),
                    number,
                },
                one.ends,
            )
        };
        ends.wait(answer, || self.requests.expire_read(&waiting.id))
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
        if one.ends.is_over() || self.visits_paused() || self.requests.is_closed() {
            return Err(over());
        }
        let refused = match decision {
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
        let saved = lock(&self.registry).update(entry)?;
        if let Some(at) = reads.open.iter().position(|one| one.project == saved.id) {
            if reads.open[at].ends.is_over() {
                reads.finish(at, Some(REFUSED));
            } else {
                match saved.ai_policy {
                    AiPolicy::Allow => reads.finish(at, None),
                    AiPolicy::LocalOnly => reads.finish(at, Some("ai_local_only")),
                    AiPolicy::Ask => reads.open[at].name.clone_from(&saved.name),
                }
            }
            self.requests.changed_reads();
        }
        Ok(saved)
    }

    pub(in crate::workspace) fn remove_listed(&self, id: &str) -> Result<RepoEntry> {
        let mut reads = lock(&self.requests.reads);
        let removed = lock(&self.registry).remove(id)?;
        if let Some(at) = reads.open.iter().position(|one| one.project == id) {
            reads.finish(at, Some("unknown_project"));
            self.requests.changed_reads();
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Home, new_entry};

    #[tokio::test]
    async fn expiry_refuses_everyone_and_the_hour_belongs_to_the_agent_and_project() {
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let workspace = Arc::new(workspace);
        let repo = workspace.restore(new_entry(home.path())).unwrap();
        // Join a question at the instant its ten minutes are over.
        let (sender, answer) = oneshot::channel();
        let open = Reading {
            id: "expired".into(),
            project: repo.id.clone(),
            name: repo.name,
            readers: vec![Reader {
                number: 0,
                name: None,
                answer: sender,
            }],
            ends: Deadline::after(0),
        };
        lock(&workspace.requests.reads).open.push(open);
        assert!(
            workspace
                .answer_read("expired", ReadDecision::Allow)
                .is_err()
        );
        let visitor = Visitor::new("one", "a", "");
        assert_eq!(
            workspace.ask_to_read(&repo.id, &visitor).await,
            Some(REFUSED)
        );
        assert_eq!(answer.await.unwrap(), Some(REFUSED));
        assert_eq!(
            workspace.ask_to_read(&repo.id, &visitor).await,
            Some(REFUSED)
        );
        assert!(workspace.requests(None).await.reads.is_empty());
        let mut reads = lock(&workspace.requests.reads);
        let key = (repo.id, visitor.name);
        let now = Deadline::after(0).wall;
        assert!((3598..=3600).contains(&(reads.quiet[&key].wall - now)));
        assert_eq!(reads.quiet.len(), 2);
        reads.quiet.insert(key.clone(), Deadline::after(0));
        reads.forget();
        assert!(!reads.quiet.contains_key(&key));
        assert_eq!(reads.quiet.len(), 1);
    }
}
