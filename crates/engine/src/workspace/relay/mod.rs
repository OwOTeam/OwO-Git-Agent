//! A ticket belongs to one task turn. A request borrows its authority but
//! cannot prolong it by keeping the stream open.

mod home;
mod messages;
mod models;
mod request;
mod selection;
pub use models::{TaskModels, TaskPreview};
pub(super) use selection::Binding;
pub use selection::{Payer, TaskRoute};
mod tries;

pub(super) use home::core_name;
use owo_git_domain::model::{AgentPolicy, AiPolicy, RepoEntry};
use owo_git_domain::task::route;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

use super::{Workspace, keys::FoundKey, lock, providers::known};
use crate::ai::{
    self, Connection, Protocol,
    relay::{Output, Thoughts},
};
use crate::store::{KeyPlace, Registry};
use crate::{EngineError, Result, keyed};

pub use crate::ai::relay::Context;
pub use home::CodexHome;
pub(super) use tries::Cache;
pub use tries::{ToolAbility, ToolTrial};

#[derive(Clone, PartialEq, Eq)]
struct Destination {
    provider: &'static str,
    model: String,
    protocol: Protocol,
    url: String,
    key: String,
    authenticated: bool,
    stamp: String,
}

impl From<&Connection> for Destination {
    fn from(value: &Connection) -> Self {
        Self {
            provider: value.spec.id,
            model: value.model.clone(),
            protocol: value.spec.protocol,
            url: value.base_url.clone(),
            key: value.key_id.clone(),
            authenticated: value.key.is_some(),
            stamp: keyed::digest(
                value.key.as_deref().unwrap_or_default().as_bytes(),
                &["task key"],
            ),
        }
    }
}

struct Turn {
    project: String,
    task: String,
    policy: AiPolicy,
    payer: Option<Payer>,
    destination: Destination,
    word: String,
    retried: Mutex<HashMap<String, usize>>,
    stopped: CancellationToken,
    thoughts: tokio::sync::Mutex<Thoughts>,
}

type Active = Arc<Mutex<HashMap<String, Arc<Turn>>>>;

pub struct Ticket {
    pub context: Context,
    id: String,
    turn: Arc<Turn>,
    active: Active,
}

impl Ticket {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn word(&self) -> &str {
        &self.turn.word
    }
    pub fn cancelled_token(&self) -> CancellationToken {
        self.turn.stopped.child_token()
    }
    pub fn stop(&self) {
        self.turn.stopped.cancel();
        lock(&self.active).remove(&self.id);
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.stop()
    }
}

// Every write of project permissions goes through these methods, including
// decisions made while an outside agent waits. No change to the file format.
pub(super) struct Projects {
    list: Registry,
    active: Active,
}

impl Projects {
    pub fn new(list: Registry) -> Self {
        Self {
            list,
            active: Active::default(),
        }
    }
    pub fn get(&self, id: &str) -> Result<RepoEntry> {
        self.list.get(id)
    }
    pub fn all(&self) -> &[RepoEntry] {
        self.list.all()
    }
    pub fn add(&mut self, entry: RepoEntry) -> Result<RepoEntry> {
        self.list.add(entry)
    }
    pub fn update(&mut self, entry: RepoEntry) -> Result<RepoEntry> {
        let old = self.list.get(&entry.id)?;
        let saved = self.list.update(entry)?;
        if old.ai_policy != saved.ai_policy || old.agent_policy != saved.agent_policy {
            self.revoke(|turn| turn.project == saved.id);
        }
        Ok(saved)
    }
    pub fn remove(&mut self, id: &str) -> Result<RepoEntry> {
        let removed = self.list.remove(id)?;
        self.revoke(|turn| turn.project == id);
        Ok(removed)
    }
    fn revoke(&self, which: impl Fn(&Turn) -> bool) {
        lock(&self.active).retain(|_, turn| {
            if which(turn) {
                turn.stopped.cancel();
                false
            } else {
                true
            }
        });
    }
}

fn denied() -> EngineError {
    EngineError::code("signed_out")
}

fn check_key(key: Option<&FoundKey>, selected: Option<&str>, required: bool) -> Result<()> {
    // Never silently switch accounts or use an inherited API key.
    if key.is_some_and(|k| k.place == KeyPlace::Environment)
        || required && key.is_none()
        || selected.is_some_and(|id| key.is_none_or(|k| k.id != id))
    {
        return Err(EngineError::code("ai_key_missing"));
    }
    Ok(())
}

impl Workspace {
    pub(super) fn provider_changed(&self, id: &str) {
        lock(&self.registry).revoke(|turn| turn.destination.provider == id);
        self.tries.remove(id);
    }

    pub fn disconnect_relay(&self, id: &str, word: &str) {
        if let Ok(turn) = self.admitted(id, word) {
            turn.stopped.cancel();
        }
    }

    pub(super) fn stop_all_relays(&self) {
        lock(&self.registry).revoke(|_| true);
    }

    pub fn stop_relay(&self, project: &str, task: &str) {
        let project = self.project_id(project);
        lock(&self.registry).revoke(|turn| turn.project == project && turn.task == task);
    }

    async fn relay_connection(&self, provider: &str, model: &str) -> Result<Connection> {
        let spec = known(provider).map_err(|e| EngineError::code(e.code))?;
        if spec.protocol == Protocol::Anthropic && !route::is_claude(model) {
            return Err(EngineError::code("relay_not_claude"));
        }
        if spec.plan {
            return Err(EngineError::code("relay_protocol"));
        }
        if model.trim().is_empty()
            || model.trim() != model
            || model.len() > 256
            || model.contains(char::is_control)
        {
            return Err(EngineError::code("ai_no_model"));
        }
        let _access = self.provider_access.read().await;
        let selected = self.choice(provider).key;
        let key = self.keys(spec).await.into_iter().find(|k| k.used);
        check_key(key.as_ref(), selected.as_deref(), spec.needs_key)?;
        let mut connection = self.connection_with(spec, key)?;
        connection.model = model.to_owned();
        ai::check_url(&connection.base_url).map_err(|e| EngineError::code(e.code))?;
        let url = reqwest::Url::parse(&connection.base_url)
            .map_err(|_| EngineError::code("ai_bad_url"))?;
        if !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(EngineError::code("ai_bad_url"));
        }
        Ok(connection)
    }

    pub async fn relay_ticket(
        &self,
        project: &str,
        task: &str,
        provider: &str,
        model: &str,
    ) -> Result<Ticket> {
        let repo = self.project(project)?;
        let connection = self.relay_connection(provider, model).await?;
        self.issue(repo, task, connection, None).await
    }

    async fn issue(
        &self,
        repo: RepoEntry,
        task: &str,
        connection: Connection,
        payer: Option<Payer>,
    ) -> Result<Ticket> {
        let mut ticket = self.register(&repo.id, task, &connection, repo.ai_policy, payer)?;
        let turn = &ticket.turn;
        ticket.context = tokio::select! {
            biased;
            () = turn.stopped.cancelled() => return Err(denied()),
            context = async {
                let (connection, _) = self.checked(turn).await?;
                Ok::<_, EngineError>(connection.context().await)
            } => context?,
        };
        Ok(ticket)
    }

    fn register(
        &self,
        project: &str,
        task: &str,
        connection: &Connection,
        policy: AiPolicy,
        payer: Option<Payer>,
    ) -> Result<Ticket> {
        let turn = Arc::new(Turn {
            payer,
            project: project.to_owned(),
            task: task.to_owned(),
            policy,
            destination: Destination::from(connection),
            word: keyed::new_key()?,
            retried: Default::default(),
            stopped: CancellationToken::new(),
            thoughts: Default::default(),
        });
        let active = lock(&self.registry).active.clone();
        let ticket = Ticket {
            context: Context::default(),
            id: keyed::new_key()?,
            turn: turn.clone(),
            active,
        };
        lock(&ticket.active).insert(ticket.id.clone(), turn);
        Ok(ticket)
    }

    fn admitted(&self, id: &str, word: &str) -> Result<Arc<Turn>> {
        let projects = lock(&self.registry);
        let turn = lock(&projects.active).get(id).cloned().ok_or_else(denied)?;
        if !keyed::same(&turn.word, word) || turn.stopped.is_cancelled() {
            return Err(denied());
        }
        Ok(turn)
    }

    pub fn relay_access(&self, id: &str, word: &str) -> Result<CancellationToken> {
        Ok(self.admitted(id, word)?.stopped.child_token())
    }

    async fn checked(&self, turn: &Turn) -> Result<(Connection, bool)> {
        let repo = lock(&self.registry).get(&turn.project)?;
        if repo.agent_policy != AgentPolicy::Allow {
            return Err(EngineError::code("agent_consent_needed"));
        }
        if repo.ai_policy != turn.policy {
            return Err(denied());
        }
        let bound = &turn.destination;
        let connection = self.relay_connection(bound.provider, &bound.model).await?;
        if *bound != Destination::from(&connection) {
            return Err(denied());
        }
        let payer = selection::payer_for(&connection, turn.policy).await?;
        if turn.payer.is_some_and(|expected| expected != payer) {
            return Err(EngineError::code("relay_choice_changed"));
        }
        if turn.stopped.is_cancelled() {
            return Err(denied());
        }
        Ok((connection, payer == Payer::Local))
    }

    /// Dropping the receiving end drops the upstream request, even during a
    /// long silence. Only one history at a time may extend a turn.
    pub async fn relay(&self, id: &str, word: &str, body: Value, output: &Output) -> Result<()> {
        let turn = self.admitted(id, word)?;
        if turn.destination.protocol == Protocol::Anthropic {
            return Err(EngineError::code("relay_protocol"));
        }
        let work = async {
            let mut thoughts = turn
                .thoughts
                .try_lock()
                .map_err(|_| EngineError::code("ai_rate_limited"))?;
            let connection = self
                .checked(&turn)
                .await
                .inspect_err(|_| turn.stopped.cancel())?;
            self.relay_request(connection, Some(&turn), &body, &mut thoughts, Some(output))
                .await?;
            Ok(())
        };
        tokio::select! {
            biased;
            ()=turn.stopped.cancelled()=>Err(denied()),
            ()=output.closed()=>{turn.stopped.cancel();Err(EngineError::code("cancelled"))},
            result=work=>result,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::store::Home;

    #[tokio::test]
    async fn a_normal_installation_can_use_file_keys_but_never_the_environment() {
        let folder = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(Home::isolated_in(folder.path())).unwrap();
        // Keep the fake file-only store. No access to the machine's keyring.
        ws.home.isolated = false;
        let secret = format!("{}-{}", "file", "only");
        ws.secrets.set("deepseek", &secret).await.unwrap();
        let connection = ws.relay_connection("deepseek", "model").await.unwrap();
        assert!(connection.key.as_deref() == Some(secret.as_str()));
        let key = FoundKey {
            id: "environment".into(),
            alias: String::new(),
            place: KeyPlace::Environment,
            used: true,
            secret,
        };
        assert_eq!(
            check_key(Some(&key), Some("environment"), false)
                .unwrap_err()
                .code,
            "ai_key_missing"
        );
    }
}
