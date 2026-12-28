//! Sharing a conversation is a second, narrower decision than reading code.
//! All changes and questions take the same lock as the code permission.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock, Weak};

use owo_git_domain::board::Agent;
use owo_git_domain::model::{AiPolicy, Settings};
use owo_git_domain::visits::Visitor;
use serde::{Deserialize, Serialize};

use super::{Deadline, ReadDecision, Reads, Requests, ToolTime, Workspace, lock};
use crate::error::{EngineError, Result};
use crate::store::{Home, read_json, write_second};

pub(super) const DENIED: &str = "talk_consent_needed";
const OFF: &str = "talk_read_off";
// Both settings.json and settings.more.json reject new fields in older releases.
const FILE: &str = "settings.sharing.json";

#[derive(Clone, Debug, Serialize)]
pub struct TalkView {
    pub agent: Agent,
    pub id: String,
    pub title: String,
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Saved {
    all: bool,
    projects: BTreeSet<String>,
}

#[derive(Serialize)]
pub struct SharingView {
    pub all: bool,
    pub projects: BTreeSet<String>,
    /// Projects where the user can withdraw a pending or temporary permission.
    pub active: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Key {
    pub project: String,
    visitor: Visitor,
    /// Neither for a list. A list never needs the second question.
    agent: Option<Agent>,
    id: String,
}

impl Key {
    fn enabled(&self, allowed: &[Agent]) -> bool {
        self.agent
            .map_or(!allowed.is_empty(), |agent| allowed.contains(&agent))
    }
}

/// Lives from before the code question through the last check before delivery.
/// Revoking and immediately allowing again must still stop an older call.
pub(in crate::workspace) struct Access {
    pub(super) key: Key,
    time: ToolTime,
    stopped: OnceLock<&'static str>,
}

impl Access {
    pub(super) fn refusal(&self, workspace: &Workspace) -> Option<&'static str> {
        self.stopped
            .get()
            .copied()
            .or_else(|| (!self.key.enabled(&workspace.allowed_agents())).then_some(OFF))
    }

    pub(in crate::workspace) fn check(&self, workspace: &Workspace) -> Result<()> {
        if let Some(why) = self.refusal(workspace) {
            return Err(EngineError::code(why));
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Sharing {
    saved: Saved,
    once: Vec<Key>,
    live: Vec<Weak<Access>>,
    pub quiet: HashMap<(String, Option<String>), Deadline>,
}

impl Sharing {
    pub(super) fn forget(&mut self) {
        self.quiet.retain(|_, until| !until.is_over());
        self.live.retain(|call| call.strong_count() > 0);
    }

    pub(super) fn allows(&self, access: &Access) -> bool {
        self.saved.all
            || self.saved.projects.contains(&access.key.project)
            || self.once.contains(&access.key)
    }

    pub(super) fn save(
        &mut self,
        workspace: &Workspace,
        project: Option<&str>,
        allow: bool,
    ) -> Result<()> {
        let mut next = self.saved.clone();
        match project {
            Some(id) if allow => {
                next.projects.insert(id.to_owned());
            }
            Some(id) => {
                next.projects.remove(id);
            }
            None => next.all = allow,
        }
        if self.saved != next {
            write_second(&workspace.home.config.join(FILE), &next)?;
            self.saved = next;
        }
        Ok(())
    }
}

impl Requests {
    pub(in crate::workspace) fn new(
        home: &Home,
        registry: &crate::store::Registry,
    ) -> Result<Self> {
        let requests = Self::default();
        let mut saved: Saved = read_json(&home.config.join(FILE))?.unwrap_or_default();
        saved.projects.retain(|id| registry.get(id).is_ok());
        lock(&requests.reads).sharing.saved = saved;
        Ok(requests)
    }
}

impl Reads {
    fn view(&self) -> SharingView {
        let mut active: BTreeSet<_> = self
            .sharing
            .once
            .iter()
            .map(|one| one.project.clone())
            .collect();
        for one in &self.open {
            if one.readers.iter().any(|reader| {
                reader
                    .access
                    .as_ref()
                    .is_some_and(|a| a.key.agent.is_some())
            }) {
                active.insert(one.project.clone());
            }
        }
        SharingView {
            all: self.sharing.saved.all,
            projects: self.sharing.saved.projects.clone(),
            active,
        }
    }

    /// Keep other readers of a shared code question waiting.
    pub(super) fn stop_sharing(&mut self, which: impl Fn(&Key) -> bool, why: &'static str) {
        self.sharing.once.retain(|key| !which(key));
        for call in self.sharing.live.iter().filter_map(Weak::upgrade) {
            if which(&call.key) {
                let _ = call.stopped.set(why);
            }
        }
        for one in &mut self.open {
            let readers = std::mem::take(&mut one.readers);
            for reader in readers {
                if reader.access.as_ref().is_some_and(|a| which(&a.key)) {
                    let _ = reader.answer.send(Some(why));
                } else {
                    one.readers.push(reader);
                }
            }
        }
        self.open.retain(|one| !one.readers.is_empty());
    }

    fn allow_sharing(&mut self, project: Option<&str>) {
        for at in (0..self.open.len()).rev() {
            let one = &self.open[at];
            if one.talk.is_some() && project.is_none_or(|id| id == one.project) {
                if one.ends().is_over() {
                    self.finish(at, Some(super::EXPIRED));
                } else {
                    self.finish(at, None);
                }
            }
        }
    }
}

impl Workspace {
    pub fn sharing(&self) -> SharingView {
        lock(&self.requests.reads).view()
    }

    pub fn set_sharing(&self, project: Option<&str>, allow: bool) -> Result<SharingView> {
        let mut reads = lock(&self.requests.reads);
        if let Some(id) = project {
            lock(&self.registry).get(id)?;
        }
        reads.sharing.save(self, project, allow)?;
        if allow {
            reads.allow_sharing(project);
        } else {
            reads.stop_sharing(
                |key| key.agent.is_some() && project.is_none_or(|id| id == key.project),
                DENIED,
            );
        }
        self.requests.changed_reads();
        Ok(reads.view())
    }

    // Keep an old list from including even one newly disabled source.
    // Always lock reads before settings, just as when asking.
    pub(in crate::workspace) fn update_read_settings(
        &self,
        next: &Settings,
        write: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let mut reads = lock(&self.requests.reads);
        let mut current = lock(&self.settings);
        write()?;
        let claude = current.read_claude == Some(true) && next.read_claude != Some(true);
        let codex = current.read_codex == Some(true) && next.read_codex != Some(true);
        if claude || codex {
            reads.stop_sharing(
                |key| match key.agent {
                    Some(Agent::Claude) => claude,
                    Some(Agent::Codex) => codex,
                    None => true,
                },
                OFF,
            );
            self.requests.changed_reads();
        }
        *current = next.clone();
        Ok(())
    }

    /// Dropping the bridge's long HTTP request also drops its grants.
    pub async fn watch_sharing(&self, connection: &str) {
        struct Connected<'a>(&'a Workspace, &'a str);
        impl Drop for Connected<'_> {
            fn drop(&mut self) {
                self.0.end_sharing(self.1);
            }
        }
        let _connected = Connected(self, connection);
        self.requests.closed().await;
    }

    pub fn end_sharing(&self, connection: &str) {
        if connection.is_empty() {
            return;
        }
        let mut reads = lock(&self.requests.reads);
        let nested = format!("{connection}/");
        reads.stop_sharing(
            |key| {
                key.visitor.connection == connection || key.visitor.connection.starts_with(&nested)
            },
            "cancelled",
        );
        self.requests.changed_reads();
    }

    pub(in crate::workspace) fn start_reading(
        &self,
        project: &str,
        visitor: &Visitor,
        agent: Option<Agent>,
        id: &str,
        time: ToolTime,
    ) -> Arc<Access> {
        let mut reads = lock(&self.requests.reads);
        reads.sharing.forget();
        let key = Key {
            project: project.to_owned(),
            visitor: visitor.clone(),
            agent,
            id: id.to_owned(),
        };
        let access = Arc::new(Access {
            key,
            time,
            stopped: OnceLock::new(),
        });
        reads.sharing.live.push(Arc::downgrade(&access));
        access
    }

    pub(in crate::workspace) async fn code_for_records(
        self: &Arc<Self>,
        access: &Arc<Access>,
    ) -> Result<()> {
        let key = &access.key;
        if lock(&self.registry).get(&key.project)?.ai_policy == AiPolicy::Allow {
            return access.check(self);
        }
        if let Some(why) = self
            .wait_to_read(&key.project, &key.visitor, &access.time, Some(access), None)
            .await
        {
            return Err(EngineError::code(why));
        }
        Ok(())
    }

    pub(in crate::workspace) async fn ask_for_records(
        self: &Arc<Self>,
        access: &Arc<Access>,
        own: bool,
    ) -> Result<()> {
        let Key {
            project,
            visitor,
            agent,
            id,
        } = &access.key;
        let Some(agent) = *agent else {
            return Ok(());
        };
        access.check(self)?;
        {
            let reads = lock(&self.requests.reads);
            if own || reads.sharing.allows(access) {
                return Ok(());
            }
            if reads
                .sharing
                .quiet
                .contains_key(&(project.clone(), visitor.name.clone()))
            {
                return Err(EngineError::code(DENIED));
            }
        }
        // Only the signed-in page sees the title. Even an unknown id asks.
        let title = self.shared_title(project, agent, id).await;
        let talk = TalkView {
            agent,
            id: id.clone(),
            title,
        };
        if let Some(why) = self
            .wait_to_read(project, visitor, &access.time, Some(access), Some(talk))
            .await
        {
            return Err(EngineError::code(why));
        }
        Ok(())
    }

    pub(super) fn answer_sharing(
        &self,
        reads: &mut Reads,
        at: usize,
        decision: ReadDecision,
    ) -> Result<()> {
        let one = &reads.open[at];
        let over = || EngineError::code("request_over");
        let access = one
            .readers
            .first()
            .and_then(|r| r.access.as_ref())
            .ok_or_else(over)?;
        if access.refusal(self).is_some()
            || lock(&self.registry).get(&one.project)?.ai_policy != AiPolicy::Allow
        {
            return Err(over());
        }
        match decision {
            ReadDecision::No => reads.finish(at, Some(DENIED)),
            ReadDecision::Once => {
                if !access.key.visitor.connection.is_empty() {
                    reads.sharing.once.push(access.key.clone());
                }
                reads.finish(at, None);
            }
            ReadDecision::Project => {
                let project = one.project.clone();
                reads.sharing.save(self, Some(&project), true)?;
                reads.allow_sharing(Some(&project));
            }
            _ => return Err(EngineError::code("bad_request")),
        }
        Ok(())
    }
}
