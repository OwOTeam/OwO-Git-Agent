//! Which model is used, and whether it may see the code.

use std::collections::BTreeMap;

use owo_git_domain::model::{AiPolicy, ModelChoice, RepoEntry};
use owo_git_domain::usage::Feature;
use serde::{Deserialize, Serialize};

use super::{Workspace, lock};
use crate::ai::{
    Connected, Connection, Effort, Message, PROVIDERS, ProviderSpec, Request, Speaker, connect,
    find_provider, is_local_url,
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
struct Choice {
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    model: String,
}

/// A provider as the interface sees it. It says where the key is, never what
/// it is.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderView {
    #[serde(flatten)]
    pub spec: ProviderSpec,
    pub current_url: String,
    pub current_model: String,
    pub key_place: Option<KeyPlace>,
    /// Runs on this computer or in a private network.
    pub local: bool,
    /// Has everything it needs for a request.
    pub ready: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderChange {
    pub base_url: String,
    pub model: String,
    /// `None` keeps the stored key.
    pub key: Option<String>,
}

impl Workspace {
    pub async fn providers(&self) -> Vec<ProviderView> {
        let mut views = Vec::new();
        for spec in PROVIDERS {
            views.push(self.view(spec).await);
        }
        views
    }

    pub(super) async fn view(&self, spec: &ProviderSpec) -> ProviderView {
        let choice = lock(&self.providers).providers.get(spec.id).cloned();
        let choice = choice.unwrap_or_default();
        let or = |value: String, default: &str| {
            if value.is_empty() {
                default.to_owned()
            } else {
                value
            }
        };
        let current_url = or(choice.base_url, spec.base_url);
        let current_model = or(choice.model, spec.model);
        let key_place = self
            .secrets
            .get(spec.id, spec.variable)
            .await
            .map(|(_, place)| place);
        ProviderView {
            spec: *spec,
            local: is_local_url(&current_url),
            ready: !current_url.is_empty()
                && !current_model.is_empty()
                && (key_place.is_some() || !spec.needs_key),
            current_url,
            current_model,
            key_place,
        }
    }

    pub async fn save_provider(&self, id: &str, change: ProviderChange) -> Result<ProviderView> {
        let spec = known(id)?;
        let base_url = change.base_url.trim().to_owned();
        if !base_url.is_empty() {
            crate::ai::check_url(&base_url)?;
        }
        let model = change.model.trim().to_owned();
        {
            let mut current = lock(&self.providers);
            let mut next = current.clone();
            next.providers
                .insert(id.to_owned(), Choice { base_url, model });
            write_json(&self.home.config.join("providers.json"), &next)?;
            *current = next;
        }
        if let Some(key) = change.key.as_deref().map(str::trim)
            && !key.is_empty()
        {
            self.secrets.set(id, key).await?;
            self.forget_balance(id)?;
        }
        Ok(self.view(spec).await)
    }

    pub async fn forget_key(&self, id: &str) -> Result<ProviderView> {
        let spec = known(id)?;
        self.secrets.remove(id).await?;
        self.forget_balance(id)?;
        Ok(self.view(spec).await)
    }

    pub(super) async fn connection(&self, id: &str) -> Result<Connection> {
        let spec = known(id)?;
        let view = self.view(spec).await;
        if view.current_url.is_empty() {
            return Err(EngineError::code("ai_not_configured"));
        }
        let key = self.secrets.get(id, spec.variable).await;
        Ok(Connection {
            base_url: view.current_url,
            model: view.current_model,
            key: key.map(|(key, _)| key),
            spec,
        })
    }

    pub async fn provider_models(&self, id: &str) -> Result<Vec<String>> {
        connect(self.connection(id).await?)?.models().await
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
        };
        let (progress, mut events) = tokio::sync::mpsc::channel(16);
        let model = connect(connection)?;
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
        if !is_local_url(&connection.base_url) {
            match repo.ai_policy {
                AiPolicy::Allow => {}
                AiPolicy::Ask => {
                    return Err(EngineError::new("ai_consent_needed", connection.spec.name));
                }
                AiPolicy::LocalOnly => return Err(EngineError::code("ai_local_only")),
            }
        }
        connect(connection)
    }
}

fn known(id: &str) -> Result<&'static ProviderSpec> {
    find_provider(id).ok_or_else(|| EngineError::new("unknown_provider", id))
}
