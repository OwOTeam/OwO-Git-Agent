//! Several keys for one provider, for example of two accounts, each with a name
//! of the user's choice. One of them is used for requests.

use owo_git_domain::usage::MAIN_KEY;
use serde::{Deserialize, Serialize};

use super::Workspace;
use super::providers::{ProviderView, known};
use super::terminals::random_id;
use crate::ai::ProviderSpec;
use crate::error::{EngineError, Result};
use crate::store::KeyPlace;

/// The key in the environment. It belongs to the system, so it can be used but
/// not changed.
const ENVIRONMENT: &str = "environment";
const MOST: usize = 20;
const LONGEST_ALIAS: usize = 40;

/// What the settings know about a key. The key itself is in the keyring.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KeyEntry {
    id: String,
    #[serde(default)]
    alias: String,
}

/// A key with its secret. It has no `Debug`, so that it cannot get into a log.
pub(super) struct FoundKey {
    pub id: String,
    pub alias: String,
    pub place: KeyPlace,
    pub used: bool,
    pub secret: String,
}

/// A key as the interface sees it: its name, never the key.
#[derive(Debug, Clone, Serialize)]
pub struct KeyView {
    pub id: String,
    /// Empty if the user gave it no name.
    pub alias: String,
    pub place: KeyPlace,
    pub used: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewKey {
    pub alias: String,
    pub key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyChange {
    pub alias: String,
    /// `None` keeps the key.
    pub key: Option<String>,
    /// Uses this key from now on. `false` changes nothing.
    pub used: bool,
}

/// The first key has the name it had when there was only one.
fn secret_name(provider: &str, key: &str) -> String {
    if key == MAIN_KEY {
        provider.to_owned()
    } else {
        format!("{provider}/{key}")
    }
}

fn short_alias(alias: &str) -> Result<String> {
    short(alias, "alias")
}

/// A name that fits on one line. `field` says which one is too long.
pub(super) fn short(name: &str, field: &str) -> Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.chars().count() > LONGEST_ALIAS {
        return Err(EngineError::new("bad_request", field));
    }
    Ok(name)
}

fn outside(spec: &ProviderSpec) -> Option<String> {
    std::env::var(spec.variable?)
        .ok()
        .filter(|key| !key.trim().is_empty())
}

impl Workspace {
    /// Check the actual store, including the original unnamed key and any
    /// secondary keys. Saved aliases alone are not proof that a key remains.
    pub(super) fn check_default(&self, id: &str) -> Result<()> {
        let spec = known(id)?;
        if spec.plan || !spec.needs_key || outside(spec).is_some() {
            return Ok(());
        }
        if self.secrets.has_saved_key(id)
            || self.choice(id).keys.iter().any(|key| {
                key.id != MAIN_KEY && self.secrets.has_saved_key(&secret_name(id, &key.id))
            })
        {
            return Ok(());
        }
        Err(EngineError::code("ai_key_missing"))
    }

    /// All keys of a provider that exist, the one in the environment last.
    pub(super) async fn keys(&self, spec: &ProviderSpec) -> Vec<FoundKey> {
        let choice = self.choice(spec.id);
        let mut entries = choice.keys;
        if !entries.iter().any(|entry| entry.id == MAIN_KEY) {
            let main = KeyEntry {
                id: MAIN_KEY.to_owned(),
                alias: String::new(),
            };
            entries.insert(0, main);
        }
        let mut found = Vec::new();
        for KeyEntry { id, alias } in entries {
            // Somebody may have tidied up the keyring.
            if let Some((secret, place)) = self.secrets.get(&secret_name(spec.id, &id), None).await
                && !secret.trim().is_empty()
            {
                found.push(FoundKey {
                    id,
                    alias,
                    place,
                    secret,
                    used: false,
                });
            }
        }
        if let Some(secret) = outside(spec) {
            found.push(FoundKey {
                id: ENVIRONMENT.to_owned(),
                alias: spec.variable.unwrap_or_default().to_owned(),
                place: KeyPlace::Environment,
                secret,
                used: false,
            });
        }
        let chosen = found
            .iter()
            .position(|key| Some(&key.id) == choice.key.as_ref());
        if let Some(key) = found.get_mut(chosen.unwrap_or(0)) {
            key.used = true;
        }
        found
    }

    pub async fn add_key(&self, provider: &str, new: NewKey) -> Result<ProviderView> {
        let spec = with_keys(provider)?;
        let _access = self.provider_access.write().await;
        let alias = short_alias(&new.alias)?;
        let secret = new.key.trim();
        let keys = self.keys(spec).await;
        if secret.is_empty() || keys.len() >= MOST {
            return Err(EngineError::new("bad_request", "key"));
        }
        let id = if keys.iter().any(|key| key.id == MAIN_KEY) {
            random_id()?[..8].to_owned()
        } else {
            MAIN_KEY.to_owned()
        };
        self.secrets
            .set(&secret_name(provider, &id), secret)
            .await?;
        let saved = self.name_key(provider, &id, alias);
        self.check_used_key(spec, &keys).await;
        saved?;
        self.forget_balance(provider, &id)?;
        Ok(self.view(spec).await)
    }

    pub async fn change_key(
        &self,
        provider: &str,
        id: &str,
        change: KeyChange,
    ) -> Result<ProviderView> {
        let spec = with_keys(provider)?;
        let _access = self.provider_access.write().await;
        let alias = short_alias(&change.alias)?;
        let keys = self.has_key(spec, id).await?;
        if id != ENVIRONMENT {
            self.name_key(provider, id, alias)?;
            if let Some(secret) = change.key.as_deref().map(str::trim)
                && !secret.is_empty()
            {
                self.secrets.set(&secret_name(provider, id), secret).await?;
                self.check_used_key(spec, &keys).await;
                self.forget_balance(provider, id)?;
            }
        }
        if change.used {
            self.choose(provider, |choice| choice.key = Some(id.to_owned()))?;
            self.check_used_key(spec, &keys).await;
        }
        Ok(self.view(spec).await)
    }

    /// Takes a key away. The next one is used if it was in use.
    pub async fn remove_key(&self, provider: &str, id: &str) -> Result<ProviderView> {
        let spec = with_keys(provider)?;
        let _access = self.provider_access.write().await;
        let keys = self.has_key(spec, id).await?;
        if id == ENVIRONMENT {
            return Err(EngineError::new("bad_request", "key"));
        }
        self.secrets.remove(&secret_name(provider, id)).await?;
        let saved = self.choose(provider, |choice| {
            choice.keys.retain(|entry| entry.id != id);
            choice.key = choice.key.take().filter(|used| used != id);
        });
        self.check_used_key(spec, &keys).await;
        saved?;
        self.forget_quota(provider, id)?;
        Ok(self.view(spec).await)
    }

    /// Stores the key of the form that knows only one.
    pub(super) async fn set_key(
        &self,
        spec: &ProviderSpec,
        secret: &str,
        save: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let keys = self.keys(spec).await;
        let used = keys.iter().find(|key| key.used && key.id != ENVIRONMENT);
        let id = used.map_or(MAIN_KEY, |key| &key.id);
        let name = secret_name(spec.id, id);
        let old = keys.iter().find(|key| key.id == id);
        // Keep readers out until both writes (or the rollback) have finished.
        // A keyring entry can shadow a successful file fallback.
        let result = async {
            self.secrets.set(&name, secret).await?;
            let saved = self.secrets.get(&name, None).await;
            if saved.is_none_or(|(value, _)| value != secret) {
                return Err(EngineError::code("ai_key_missing"));
            }
            self.forget_balance(spec.id, id)?;
            save()
        }
        .await;
        if let Err(error) = result {
            if let Some(old) = old {
                self.secrets.set(&name, &old.secret).await?;
            } else {
                self.secrets.remove(&name).await?;
            }
            return Err(error);
        }
        self.check_used_key(spec, &keys).await;
        Ok(())
    }

    async fn check_used_key(&self, spec: &ProviderSpec, before: &[FoundKey]) {
        fn used(keys: &[FoundKey]) -> Option<(&str, &str)> {
            keys.iter()
                .find(|k| k.used)
                .map(|k| (k.id.as_str(), k.secret.as_str()))
        }
        if used(before) != used(&self.keys(spec).await) {
            self.provider_changed(spec.id);
        }
    }

    async fn has_key(&self, spec: &ProviderSpec, id: &str) -> Result<Vec<FoundKey>> {
        let keys = self.keys(spec).await;
        if !keys.iter().any(|key| key.id == id) {
            return Err(EngineError::new("ai_key_missing", id));
        }
        Ok(keys)
    }

    fn name_key(&self, provider: &str, id: &str, alias: String) -> Result<()> {
        self.choose(provider, |choice| {
            match choice.keys.iter_mut().find(|entry| entry.id == id) {
                Some(entry) => entry.alias = alias,
                None if id == MAIN_KEY && alias.is_empty() => {}
                None => {
                    let id = id.to_owned();
                    let at = if id == MAIN_KEY { 0 } else { choice.keys.len() };
                    choice.keys.insert(at, KeyEntry { id, alias });
                }
            }
        })
    }
}

/// A plan has a session instead, which nobody enters by hand.
fn with_keys(id: &str) -> Result<&'static ProviderSpec> {
    let spec = known(id)?;
    if spec.plan {
        return Err(EngineError::new("bad_request", "key"));
    }
    Ok(spec)
}

impl From<FoundKey> for KeyView {
    fn from(key: FoundKey) -> Self {
        KeyView {
            id: key.id,
            alias: key.alias,
            place: key.place,
            used: key.used,
        }
    }
}
