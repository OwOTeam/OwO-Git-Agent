//! Several keys for one provider, for example of two accounts, each with a name
//! of the user's choice. One of them is used for requests.

use owo_git_domain::usage::MAIN_KEY;
use serde::{Deserialize, Serialize};

use super::Workspace;
use super::providers::{ProviderView, known};
use super::terminals::random_id;
use crate::ai::{ProviderSpec, is_local_url};
use crate::error::{EngineError, Result};
use crate::store::{KeyPlace, UNREADABLE};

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

/// The keys of a provider, as far as they can be read right now.
#[derive(Default)]
pub(super) struct Keys {
    pub found: Vec<FoundKey>,
    /// Ids that the keyring said nothing about. Each may be a key or not.
    pub unread: Vec<String>,
    /// The key in use is one of these. Then none of the others is used in its
    /// place: it can belong to another account, and somebody else would pay.
    pub used_unread: bool,
}

impl Keys {
    fn find(&self, id: &str) -> Result<Option<&FoundKey>> {
        if self.unread.iter().any(|unread| unread == id) {
            return Err(EngineError::code(UNREADABLE));
        }
        Ok(self.found.iter().find(|key| key.id == id))
    }

    /// The one for a request. `None` if there is certainly no key.
    pub fn used(self) -> Result<Option<FoundKey>> {
        if self.used_unread {
            return Err(EngineError::code(UNREADABLE));
        }
        Ok(self.found.into_iter().find(|key| key.used))
    }

    /// Why there is none to work with.
    pub fn none_found(&self) -> EngineError {
        EngineError::code(match self.unread.is_empty() {
            true => "ai_key_missing",
            false => UNREADABLE,
        })
    }

    fn in_use(&self) -> Option<(&str, &str)> {
        let used = self.found.iter().find(|key| key.used)?;
        Some((&used.id, &used.secret))
    }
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
        let choice = self.choice(id);
        let others = choice.keys.iter().filter(|key| key.id != MAIN_KEY);
        let names = others.map(|key| secret_name(id, &key.id));
        let mut unread = None;
        for name in std::iter::once(id.to_owned()).chain(names) {
            match self.secrets.has_saved_key(&name) {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(error) => unread = Some(error),
            }
        }
        Err(unread.unwrap_or_else(|| EngineError::code("ai_key_missing")))
    }

    /// All keys of a provider that exist, the one in the environment last.
    pub(super) async fn keys(&self, spec: &ProviderSpec) -> Keys {
        let is_known = self.has_record(spec.id);
        let choice = self.choice(spec.id);
        let address = match choice.base_url.is_empty() {
            true => spec.base_url,
            false => &choice.base_url,
        };
        // Saving a key always leaves a record, and Ollama on this computer rarely
        // has one. A keyring that never answers must not stop them. A gateway
        // often has one, also on this computer.
        let is_open = matches!(spec.id, "ollama" | "lmstudio") && is_local_url(address);
        let rarely_there = !is_known || is_open;
        let mut entries = choice.keys;
        let is_named = entries.iter().any(|entry| entry.id == MAIN_KEY);
        if !is_named {
            let main = KeyEntry {
                id: MAIN_KEY.to_owned(),
                alias: String::new(),
            };
            entries.insert(0, main);
        }
        let mut keys = Keys::default();
        // In the order of the list, whether they could be read or not.
        let mut ids = Vec::new();
        for KeyEntry { id, alias } in entries {
            match self.secrets.get(&secret_name(spec.id, &id)).await {
                Ok(Some((secret, place))) if !secret.trim().is_empty() => {
                    ids.push(id.clone());
                    keys.found.push(FoundKey {
                        id,
                        alias,
                        place,
                        secret,
                        used: false,
                    });
                }
                // Somebody may have tidied up the keyring.
                Ok(_) => {}
                Err(_) => {
                    let is_guess = id == MAIN_KEY && !is_named;
                    if !(is_guess && rarely_there) {
                        ids.push(id.clone());
                    }
                    keys.unread.push(id);
                }
            }
        }
        if let Some(secret) = outside(spec) {
            ids.push(ENVIRONMENT.to_owned());
            keys.found.push(FoundKey {
                id: ENVIRONMENT.to_owned(),
                alias: spec.variable.unwrap_or_default().to_owned(),
                place: KeyPlace::Environment,
                secret,
                used: false,
            });
        }
        let chosen = ids.iter().find(|id| Some(*id) == choice.key.as_ref());
        if let Some(chosen) = chosen.or(ids.first()) {
            keys.used_unread = keys.unread.contains(chosen);
            for key in &mut keys.found {
                key.used = key.id == *chosen;
            }
        }
        keys
    }

    pub async fn add_key(&self, provider: &str, new: NewKey) -> Result<ProviderView> {
        let spec = with_keys(provider)?;
        let _access = self.provider_access.write().await;
        let alias = short_alias(&new.alias)?;
        let secret = new.key.trim();
        let keys = self.keys(spec).await;
        if secret.is_empty() || keys.found.len() + keys.unread.len() >= MOST {
            return Err(EngineError::new("bad_request", "key"));
        }
        // One that cannot be read right now may be there, and must not be replaced.
        let id = if !matches!(keys.find(MAIN_KEY), Ok(None)) {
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
        if keys.used_unread {
            return Err(EngineError::code(UNREADABLE));
        }
        let used = keys.found.iter().find(|key| key.used);
        let used = used.filter(|key| key.id != ENVIRONMENT);
        let id = used.map_or(MAIN_KEY, |key| &key.id);
        let name = secret_name(spec.id, id);
        // Known before anything is written: if this fails later, the old key
        // comes back, and one that was only unread would be deleted instead.
        let old = keys.find(id)?;
        // Keep readers out until both writes (or the rollback) have finished.
        // A keyring entry can shadow a successful file fallback.
        let result = async {
            self.secrets.set(&name, secret).await?;
            let saved = self.secrets.get(&name).await?;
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

    /// A key that cannot be read any more counts as another one.
    async fn check_used_key(&self, spec: &ProviderSpec, before: &Keys) {
        if before.in_use() != self.keys(spec).await.in_use() {
            self.provider_changed(spec.id);
        }
    }

    async fn has_key(&self, spec: &ProviderSpec, id: &str) -> Result<Keys> {
        let keys = self.keys(spec).await;
        if keys.find(id)?.is_none() {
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
