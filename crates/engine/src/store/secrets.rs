//! API keys. They go to the keyring of the operating system. If there is none,
//! for example on a server, they go to a file only the owner can read.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use super::files::{Home, read_json, write_json};
use crate::error::{EngineError, Result};

const SERVICE: &str = "owo-git-agent";

/// Where a key was found. The key itself never reaches the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPlace {
    Keyring,
    File,
    Environment,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Content {
    keys: BTreeMap<String, String>,
}

pub struct SecretStore {
    file: PathBuf,
    /// All keys share the file. Whoever changes one reads and writes the whole
    /// file, so two at once would lose the key of the first.
    changing: Mutex<()>,
    use_keyring: bool,
}

impl SecretStore {
    pub fn new(home: &Home) -> Self {
        SecretStore {
            file: home.config.join("keys.json"),
            changing: Mutex::new(()),
            use_keyring: !home.isolated,
        }
    }

    pub async fn get(&self, id: &str, variable: Option<&str>) -> Option<(String, KeyPlace)> {
        if self.use_keyring
            && let Ok(key) = with_entry(id, |entry| entry.get_password()).await
        {
            return Some((key, KeyPlace::Keyring));
        }
        if let Some(key) = self.read_file().ok()?.keys.remove(id) {
            return Some((key, KeyPlace::File));
        }
        let key = std::env::var(variable?).ok()?;
        (!key.is_empty()).then_some((key, KeyPlace::Environment))
    }

    /// Saving settings is synchronous. Only a change of provider needs this check.
    pub(crate) fn has_saved_key(&self, id: &str) -> bool {
        let read = || entry(id).and_then(|entry| entry.get_password());
        if self.use_keyring {
            let key = match tokio::runtime::Handle::try_current() {
                Ok(runtime)
                    if runtime.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread =>
                {
                    tokio::task::block_in_place(read)
                }
                _ => read(),
            };
            if let Ok(key) = key {
                return !key.trim().is_empty();
            }
        }
        self.read_file().is_ok_and(|content| {
            content
                .keys
                .get(id)
                .is_some_and(|key| !key.trim().is_empty())
        })
    }

    pub async fn set(&self, id: &str, key: &str) -> Result<KeyPlace> {
        let secret = key.to_owned();
        if self.use_keyring
            && with_entry(id, move |entry| entry.set_password(&secret))
                .await
                .is_ok()
        {
            // An older copy in the file would otherwise stay behind.
            self.remove_from_file(id)?;
            return Ok(KeyPlace::Keyring);
        }
        let _alone = self.alone();
        let mut content = self.read_file()?;
        content.keys.insert(id.to_owned(), key.to_owned());
        write_json(&self.file, &content)?;
        Ok(KeyPlace::File)
    }

    pub async fn remove(&self, id: &str) -> Result<()> {
        if self.use_keyring {
            // Fails when there is no such entry, which is the wanted state.
            let _ = with_entry(id, |entry| entry.delete_credential()).await;
        }
        self.remove_from_file(id)
    }

    fn remove_from_file(&self, id: &str) -> Result<()> {
        let _alone = self.alone();
        let mut content = self.read_file()?;
        if content.keys.remove(id).is_some() {
            write_json(&self.file, &content)?;
        }
        Ok(())
    }

    fn alone(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read_file(&self) -> Result<Content> {
        Ok(read_json(&self.file)?.unwrap_or_default())
    }
}

/// Whether the keyring of this system can be reached. Asked once.
static KEYRING: LazyLock<bool> = LazyLock::new(|| connect().is_ok());

fn connect() -> keyring_core::Result<()> {
    #[cfg(windows)]
    let store = windows_native_keyring_store::Store::new()?;
    #[cfg(target_os = "macos")]
    let store = apple_native_keyring_store::keychain::Store::new()?;
    #[cfg(target_os = "linux")]
    let store = zbus_secret_service_keyring_store::Store::new()?;
    keyring_core::set_default_store(store);
    Ok(())
}

fn entry(id: &str) -> keyring_core::Result<keyring_core::Entry> {
    if !*KEYRING {
        return Err(keyring_core::Error::NoDefaultStore);
    }
    keyring_core::Entry::new(SERVICE, id)
}

/// The keyring library waits for the system, so it runs on its own thread.
async fn with_entry<T: Send + 'static>(
    id: &str,
    action: impl FnOnce(&keyring_core::Entry) -> keyring_core::Result<T> + Send + 'static,
) -> Result<T> {
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || entry(&id).and_then(|entry| action(&entry)))
        .await
        .map_err(|error| EngineError::broken("keyring_failed", &error))?
        .map_err(|error| EngineError::new("keyring_failed", error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    /// The first look at a history makes a key of its own while the user saves one.
    #[test]
    fn keys_saved_at_the_same_moment_are_all_kept() {
        let folder = tempfile::tempdir().unwrap();
        let store = SecretStore::new(&Home::isolated_in(folder.path()));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let start = Barrier::new(8);
        std::thread::scope(|scope| {
            for at in 0..8 {
                let (store, runtime, start) = (&store, &runtime, &start);
                scope.spawn(move || {
                    start.wait();
                    for turn in 0..10 {
                        let id = format!("{at}-{turn}");
                        runtime.block_on(store.set(&id, "made-up")).unwrap();
                    }
                    runtime.block_on(store.remove(&format!("{at}-0"))).unwrap();
                });
            }
        });
        let kept = store.read_file().unwrap().keys;
        assert_eq!(kept.len(), 72);
        assert!(!kept.contains_key("0-0"));
    }
}
