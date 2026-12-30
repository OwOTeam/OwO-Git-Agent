//! Which model is used, and whether it may see the code.

use std::collections::BTreeMap;

use owo_git_domain::model::{AiPolicy, ModelChoice, RepoEntry};
use owo_git_domain::usage::{Feature, MAIN_KEY};
use serde::{Deserialize, Serialize};

use super::keys::{FoundKey, KeyEntry, KeyView, Keys, short};
use super::{Workspace, lock};
use crate::ai::{
    CUSTOM, Connected, Connection, Effort, Message, PROVIDERS, ProviderSpec, Request, Speaker,
    connect, find_provider, is_local_url, is_this_computer,
};
use crate::error::{EngineError, Result};
use crate::store::{KeyPlace, write_json};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderSettings {
    providers: BTreeMap<String, Choice>,
}

/// What the user changed. Empty fields use the values of the catalog.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Choice {
    /// Only a gateway of the user's own has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default)]
    pub(super) base_url: String,
    #[serde(default)]
    model: String,
    /// Names of the keys, in the order they were added.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyEntry>,
    /// Id of the key in use. Without it, that is the first one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// A provider as the interface sees it. It says where the key is, never what
/// it is.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderView {
    #[serde(flatten)]
    pub spec: ProviderSpec,
    pub name: String,
    /// The user has given it this name.
    pub named: bool,
    pub current_url: String,
    pub current_model: String,
    /// Of the key in use.
    pub key_place: Option<KeyPlace>,
    pub keys: Vec<KeyView>,
    /// Runs on this computer or in a private network.
    pub local: bool,
    /// Runs on this computer. `local` without this is the own network.
    pub this_computer: bool,
    /// The keyring does not say right now whether there is a key, or which. That
    /// is not the same as having none.
    pub key_unread: bool,
    /// Keep a configured provider visible even before it can answer.
    pub set_up: bool,
    /// Has everything it needs for a request.
    pub ready: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderChange {
    /// Only for a gateway of the user's own. Empty: its usual name. `None`
    /// keeps it.
    pub name: Option<String>,
    pub base_url: String,
    pub model: String,
    /// Replaces the key in use. `None` keeps it.
    pub key: Option<String>,
}

impl Workspace {
    pub async fn providers(&self) -> Vec<ProviderView> {
        let mut views = Vec::new();
        for spec in PROVIDERS {
            let view = self.view(spec).await;
            if !spec.private || view.set_up {
                views.push(view);
            }
        }
        views
    }

    /// Something was saved for it once: an address, a model or a key.
    pub(super) fn has_record(&self, id: &str) -> bool {
        lock(&self.providers).providers.contains_key(id)
    }

    /// A catalog address or an empty record left by removing a key is not a choice.
    fn is_set_up(&self, spec: &ProviderSpec, choice: &Choice, keys: &Keys) -> bool {
        !choice.base_url.is_empty()
            || !choice.model.is_empty()
            || keys.found.iter().any(|key| key.place != KeyPlace::Environment)
            // Saving a key always leaves a record, and the keyring cannot be asked.
            || (keys.used_unread && self.has_record(spec.id))
            || lock(&self.settings).default_provider.as_deref() == Some(spec.id)
            || (matches!(spec.id, "ollama" | "lmstudio") && self.tries.has_list(spec.id))
    }

    /// What to call a provider: the name the user gave it, or the usual one.
    pub(super) fn name_of(&self, id: &str) -> String {
        let own = self.choice(id).name;
        if !own.is_empty() {
            return own;
        }
        find_provider(id).map_or(id, |spec| spec.name).to_owned()
    }

    pub(super) fn choice(&self, id: &str) -> Choice {
        let all = lock(&self.providers);
        all.providers.get(id).cloned().unwrap_or_default()
    }

    /// Changes what is saved about a provider.
    pub(super) fn choose(&self, id: &str, change: impl FnOnce(&mut Choice)) -> Result<()> {
        let mut current = lock(&self.providers);
        let mut next = current.clone();
        change(next.providers.entry(id.to_owned()).or_default());
        write_json(&self.home.config.join("providers.json"), &next)?;
        let before = current.providers.get(id).cloned().unwrap_or_default();
        let after = &next.providers[id];
        if before.base_url != after.base_url {
            self.provider_changed(id);
        } else if before.model != after.model {
            self.tries.default_changed();
        }
        *current = next;
        Ok(())
    }

    pub(super) async fn view(&self, spec: &ProviderSpec) -> ProviderView {
        let keys = self.keys(spec).await;
        let mut view = self.view_with(spec, keys);
        if spec.plan {
            // There is a session and not a key. The user may have signed in
            // without agreeing that the plan is used.
            view.keys.clear();
            let session = self.chatgpt_session().await;
            view.key_unread |= session.is_err();
            view.ready &= matches!(session, Ok(Some(session)) if session.plan);
            view.set_up = view.ready || (view.key_unread && view.set_up);
        }
        view
    }

    pub(super) fn view_with(&self, spec: &ProviderSpec, keys: Keys) -> ProviderView {
        let choice = self.choice(spec.id);
        let set_up = self.is_set_up(spec, &choice, &keys);
        let or = |value: String, default: &str| {
            if value.is_empty() {
                default.to_owned()
            } else {
                value
            }
        };
        // Access to the plan must not be sent anywhere else.
        let current_url = if spec.plan {
            self.chatgpt.api.clone()
        } else {
            or(choice.base_url, spec.base_url)
        };
        let current_model = or(choice.model, spec.model);
        let used = keys.found.iter().find(|key| key.used);
        let key_place = used.map(|key| key.place);
        ProviderView {
            spec: *spec,
            name: self.name_of(spec.id),
            named: !choice.name.is_empty(),
            local: is_local_url(&current_url),
            this_computer: is_this_computer(&current_url),
            set_up,
            ready: !current_url.is_empty()
                && !current_model.is_empty()
                && !keys.used_unread
                && (key_place.is_some() || !spec.needs_key),
            current_url,
            current_model,
            key_place,
            key_unread: keys.used_unread,
            keys: keys.found.into_iter().map(KeyView::from).collect(),
        }
    }

    pub async fn save_provider(&self, id: &str, change: ProviderChange) -> Result<ProviderView> {
        let spec = known(id)?;
        let base_url = change.base_url.trim().to_owned();
        if spec.plan && (!base_url.is_empty() || change.key.is_some()) {
            return Err(EngineError::new("bad_request", "base_url"));
        }
        if !base_url.is_empty() {
            crate::ai::check_url(&base_url)?;
        }
        let name = change.name.as_deref().map(|name| short(name, "name"));
        let name = name.transpose()?;
        if spec.id != CUSTOM && name.as_ref().is_some_and(|name| !name.is_empty()) {
            return Err(EngineError::new("bad_request", "name"));
        }
        let key = change
            .key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty());
        let _access = self.provider_access.write().await;
        if spec.needs_key && !spec.plan && key.is_none() {
            let keys = self.keys(spec).await;
            if keys.found.is_empty() {
                return Err(keys.none_found());
            }
        }
        let model = change.model.trim().to_owned();
        let save = || {
            self.choose(id, |choice| {
                if let Some(name) = name {
                    choice.name = name;
                }
                choice.base_url = base_url;
                choice.model = model;
            })
        };
        if let Some(key) = key {
            self.set_key(spec, key, save).await?;
        } else {
            save()?;
        }
        Ok(self.view(spec).await)
    }

    /// The model the user has chosen for a provider, or nothing.
    pub(super) fn chosen_model(&self, id: &str) -> String {
        self.choice(id).model
    }

    pub(super) fn choose_model(&self, id: &str, model: &str) -> Result<()> {
        self.choose(id, |choice| choice.model = model.to_owned())
    }

    pub(super) async fn connection(&self, id: &str) -> Result<Connection> {
        let spec = known(id)?;
        let access = self.provider_access.read().await;
        let mut key = self.keys(spec).await.used()?;
        if spec.plan {
            // Plans have a fixed URL. Do not block edits during token renewal.
            drop(access);
            let access = self.chatgpt_access().await?;
            if let Some(key) = &mut key {
                key.secret = access;
            }
        }
        self.connection_with(spec, key)
    }

    pub(super) fn connection_with(
        &self,
        spec: &'static ProviderSpec,
        key: Option<FoundKey>,
    ) -> Result<Connection> {
        let view = self.view_with(spec, Keys::default());
        Self::connection_at(spec, &view, key)
    }

    pub(super) fn connection_at(
        spec: &'static ProviderSpec,
        view: &ProviderView,
        key: Option<FoundKey>,
    ) -> Result<Connection> {
        if view.current_url.is_empty() {
            return Err(EngineError::code("ai_not_configured"));
        }
        let (key_id, key) = key.map_or((MAIN_KEY.to_owned(), None), |key| {
            (key.id, Some(key.secret))
        });
        Ok(Connection {
            base_url: view.current_url.clone(),
            model: view.current_model.clone(),
            key,
            key_id,
            spec,
        })
    }

    pub async fn provider_models(&self, id: &str) -> Result<Vec<String>> {
        let started = self.tries.revision();
        let models = connect(self.connection(id).await?)?.models().await?;
        self.tries.models(id, &models, started);
        Ok(models)
    }

    /// Sends one very short request. It checks address, key and model name.
    pub async fn test_provider(&self, id: &str) -> Result<String> {
        let connection = self.connection(id).await?;
        if connection.model.is_empty() {
            return Err(EngineError::code("ai_no_model"));
        }
        let request = Request {
            system: "This is a connection test.".to_owned(),
            messages: vec![Message {
                speaker: Speaker::User,
                text: "Reply with the single word OK.".to_owned(),
            }],
            schema: None,
            effort: Effort::Low,
            tools: Vec::new(),
            rounds: Vec::new(),
        };
        let (progress, mut events) = tokio::sync::mpsc::channel(16);
        let local = connection.stays_here().await;
        let mut model = connect(connection)?;
        model.local = local;
        // The progress is of no interest, but somebody has to receive it.
        let listen = async { while events.recv().await.is_some() {} };
        let answer = async move {
            let (project, feature) = ("", Feature::Test);
            let answer = self.ask(&model, &request, &progress, project, feature);
            answer.await.map(|answer| answer.text)
        };
        tokio::join!(answer, listen).0
    }

    /// The usual model, if the project may use it.
    pub(super) async fn model_for(&self, repo: &RepoEntry) -> Result<Connected> {
        self.model_of(repo, None).await
    }

    /// The model for questions about a project, which can be another one.
    pub(super) async fn chat_model_for(&self, repo: &RepoEntry) -> Result<Connected> {
        self.model_of(repo, repo.chat_model.as_ref()).await
    }

    /// The usual model, to say what it would get and cost. Whether the project
    /// may use it is asked before anything is sent.
    pub(super) async fn model_to_show(&self, repo: &RepoEntry) -> Result<Connected> {
        let mut allowed = repo.clone();
        if allowed.ai_policy == AiPolicy::Ask {
            allowed.ai_policy = AiPolicy::Allow;
        }
        self.model_of(&allowed, None).await
    }

    async fn model_of(&self, repo: &RepoEntry, choice: Option<&ModelChoice>) -> Result<Connected> {
        let usual = || self.settings().default_provider;
        let id = choice.map(|choice| choice.provider.clone()).or_else(usual);
        let id = id.ok_or_else(|| EngineError::code("ai_not_configured"))?;
        let mut connection = self.connection(&id).await?;
        if let Some(choice) = choice {
            connection.model = choice.model.clone();
        }
        if connection.model.is_empty() {
            return Err(EngineError::code("ai_no_model"));
        }
        let local = connection.stays_here().await;
        if !local {
            match repo.ai_policy {
                AiPolicy::Allow => {}
                AiPolicy::Ask => {
                    return Err(EngineError::new("ai_consent_needed", self.name_of(&id)));
                }
                AiPolicy::LocalOnly => return Err(EngineError::code("ai_local_only")),
            }
        }
        let mut model = connect(connection)?;
        model.local = local;
        Ok(model)
    }
}

pub(super) fn known(id: &str) -> Result<&'static ProviderSpec> {
    find_provider(id).ok_or_else(|| EngineError::new("unknown_provider", id))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::store::Home;

    #[tokio::test]
    async fn only_local_catalogs_count_as_discovery() {
        let folder = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
        for id in ["ollama", "lmstudio", "gemini"] {
            let spec = known(id).unwrap();
            let started = workspace.tries.revision();
            workspace.tries.models(id, &[], started);
            assert_eq!(workspace.view(spec).await.set_up, id != "gemini");
            workspace.provider_changed(id);
            workspace.tries.models(id, &["late".to_owned()], started);
            assert!(!workspace.view(spec).await.set_up);
        }
    }
}
