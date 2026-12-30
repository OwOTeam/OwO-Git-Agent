//! A model's limit can be looked up independently of asking a question.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use owo_git_domain::model::{AiPolicy, RepoEntry};
use serde::Serialize;
use tokio::time::timeout;

use super::keys::Keys;
use super::providers::known;
use super::{Workspace, lock};
use crate::ai::context_limit::Lookup;
use crate::ai::{PATIENCE, check_url, is_local_url};
use crate::error::{EngineError, Result};
use crate::store::{read_json, write_json};

const FILE: &str = "chat-context-limits.json";
const FRESH: Duration = Duration::from_secs(600);
type Choices = BTreeMap<String, BTreeMap<String, NonZeroU32>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextLimitSource {
    Provider,
    User,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ContextLimit {
    pub limit: Option<u32>,
    pub source: ContextLimitSource,
}

impl ContextLimit {
    fn set(limit: u32, source: ContextLimitSource) -> Self {
        Self {
            limit: Some(limit),
            source,
        }
    }

    fn from_provider(limit: Option<u32>) -> Self {
        limit.map_or(
            Self {
                limit: None,
                source: ContextLimitSource::Unknown,
            },
            |limit| Self::set(limit, ContextLimitSource::Provider),
        )
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Destination {
    provider: &'static str,
    model: String,
    base_url: String,
}

#[derive(Default)]
pub(super) struct Limits {
    writing: Mutex<()>,
    cloud: Mutex<BTreeMap<Destination, (Instant, u32)>>,
}

impl Limits {
    fn save(
        &self,
        path: &Path,
        provider: &str,
        model: &str,
        limit: Option<NonZeroU32>,
    ) -> Result<()> {
        let _writing = lock(&self.writing);
        let mut choices: Choices = read_json(path)?.unwrap_or_default();
        if let Some(number) = limit {
            choices
                .entry(provider.to_owned())
                .or_default()
                .insert(model.to_owned(), number);
        } else if let Some(models) = choices.get_mut(provider) {
            models.remove(model);
            if models.is_empty() {
                choices.remove(provider);
            }
        } else {
            return Ok(());
        }
        write_json(path, &choices)
    }

    fn cached(&self, place: &Destination) -> Option<u32> {
        let cloud = lock(&self.cloud);
        let (at, limit) = cloud.get(place)?;
        (at.elapsed() < FRESH).then_some(*limit)
    }

    pub(super) fn expire(&self) {
        lock(&self.cloud).retain(|_, (at, _)| at.elapsed() < FRESH);
    }
}

impl Workspace {
    pub async fn chat_context_limit(
        &self,
        id: &str,
        provider: &str,
        model: &str,
    ) -> Result<ContextLimit> {
        let repo = self.repo(id)?;
        check_model(provider, model)?;
        Ok(self.context_limit_for(&repo, provider, model).await)
    }

    pub async fn set_chat_context_limit(
        &self,
        id: &str,
        provider: &str,
        model: &str,
        limit: Option<u32>,
    ) -> Result<ContextLimit> {
        let repo = self.repo(id)?;
        check_model(provider, model)?;
        let choice = limit
            .map(|value| {
                NonZeroU32::new(value).ok_or_else(|| EngineError::new("bad_request", "limit"))
            })
            .transpose()?;
        self.context_limits
            .save(&self.home.config.join(FILE), provider, model, choice)?;
        if let Some(number) = choice {
            return Ok(ContextLimit::set(number.get(), ContextLimitSource::User));
        }
        Ok(self.context_limit_for(&repo, provider, model).await)
    }

    fn context_override(&self, provider: &str, model: &str) -> Option<ContextLimit> {
        let choices = read_json::<Choices>(&self.home.config.join(FILE)).ok()??;
        let number = choices.get(provider)?.get(model)?;
        Some(ContextLimit::set(number.get(), ContextLimitSource::User))
    }

    async fn context_limit_for(
        &self,
        repo: &RepoEntry,
        provider: &str,
        model: &str,
    ) -> ContextLimit {
        if let Some(version) = self.context_override(provider, model) {
            return version;
        }
        let from_provider = timeout(PATIENCE, self.read_context_limit(repo, provider, model))
            .await
            .ok()
            .flatten();
        // The user may have saved a number while the provider was answering.
        self.context_override(provider, model)
            .unwrap_or_else(|| ContextLimit::from_provider(from_provider))
    }

    async fn read_context_limit(
        &self,
        repo: &RepoEntry,
        provider: &str,
        model: &str,
    ) -> Option<u32> {
        let (lookup, target, destination) = {
            let _access = self.provider_access.read().await;
            let spec = known(provider).ok()?;
            let view = self.view_with(spec, Keys::default());
            let mut target = Self::connection_at(spec, &view, None).ok()?;
            target.model = model.to_owned();
            let lookup = Lookup::at(&target)?;
            if repo.ai_policy == AiPolicy::LocalOnly && !target.is_local() {
                return None;
            }
            check_url(&target.base_url).ok()?;
            let address = reqwest::Url::parse(&target.base_url).ok()?;
            if address.query().is_some() || address.fragment().is_some() {
                return None;
            }
            let destination = (!is_local_url(&target.base_url)).then(|| Destination {
                provider: spec.id,
                model: target.model.clone(),
                base_url: target.base_url.clone(),
            });
            if let Some(place) = &destination
                && let Some(number) = self.context_limits.cached(place)
            {
                return Some(number);
            }
            let key = self.keys(spec).await.used().ok()?;
            if key.is_none() {
                let selected = repo
                    .chat_model
                    .as_ref()
                    .is_some_and(|choice| choice.provider == provider);
                if spec.needs_key || !(view.set_up || selected) {
                    return None;
                }
            }
            target.key = key.map(|key| key.secret);
            (lookup, target, destination)
        };
        let limit = lookup
            .read(&target, repo.ai_policy == AiPolicy::LocalOnly)
            .await?;
        if let Some(place) = destination {
            lock(&self.context_limits.cloud).insert(place, (Instant::now(), limit));
        }
        Some(limit)
    }
}

fn check_model(provider: &str, model: &str) -> Result<()> {
    known(provider)?;
    if model.is_empty()
        || model.trim() != model
        || model.len() > 256
        || model.contains(char::is_control)
    {
        return Err(EngineError::new("bad_request", "model"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_cloud_values_after_ten_minutes() {
        let limits = Limits::default();
        let place = |model: &str| Destination {
            provider: "deepseek",
            model: model.to_owned(),
            base_url: "https://example.invalid".to_owned(),
        };
        lock(&limits.cloud).insert(place("old"), (Instant::now() - FRESH, 10));
        lock(&limits.cloud).insert(place("new"), (Instant::now(), 20));
        assert_eq!(limits.cached(&place("old")), None);
        assert_eq!(limits.cached(&place("new")), Some(20));
        limits.expire();
        assert_eq!(lock(&limits.cloud).len(), 1);
    }
}
