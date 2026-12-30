//! API keys. They go to the keyring of the operating system. If there is none,
//! for example on a server, they go to a file only the owner can read.
//!
//! "There is no such key" and "it cannot be read right now" are different
//! answers. Whoever takes the second for the first makes a new key in place of
//! the old one, or tells the user that they have been signed out.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::files::{Home, read_json, write_json};
use super::keyring::{Answer, Keyring, Refusal, SystemKeyring};
use crate::error::{EngineError, Result};

/// The code for a key that may be there, but cannot be read right now.
pub const UNREADABLE: &str = "key_unreadable";

/// Before a silent keyring is asked again. Two times help over a busy moment,
/// and a page that waits for a key opens within a second all the same.
const PAUSES: [Duration; 2] = [Duration::from_millis(150), Duration::from_millis(450)];

/// One page reads the keys of every provider. After a keyring stayed silent,
/// the others are asked for only once, or the pauses would add up.
const NO_PAUSES_FOR: Duration = Duration::from_secs(5);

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
    system: System,
}

impl SecretStore {
    pub fn new(home: &Home) -> Self {
        // A test never touches the real one.
        let keyring = (!home.isolated).then(|| Arc::new(SystemKeyring) as Arc<dyn Keyring>);
        SecretStore {
            file: home.config.join("keys.json"),
            changing: Mutex::new(()),
            system: System {
                keyring,
                silent: Arc::default(),
            },
        }
    }

    /// For tests: another keyring in place of the one of the system.
    pub fn with_keyring(mut self, keyring: Arc<dyn Keyring>) -> Self {
        self.system.keyring = Some(keyring);
        self
    }

    /// `None` only if there is certainly no such key. A keyring that does not
    /// answer is an error, also if the file has a key of this name: the keyring
    /// may hold another one, and nobody could tell which of them is used.
    pub async fn get(&self, id: &str) -> Result<Option<(String, KeyPlace)>> {
        let name = id.to_owned();
        let answer = self.system.ask(move |keyring| keyring.read(&name)).await;
        self.found(id, answer)
    }

    /// Saving settings is synchronous. Only a change of provider needs this check.
    pub(crate) fn has_saved_key(&self, id: &str) -> Result<bool> {
        let read = || self.system.ask_here(|keyring| keyring.read(id));
        let answer = match tokio::runtime::Handle::try_current() {
            Ok(runtime)
                if runtime.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread =>
            {
                tokio::task::block_in_place(read)
            }
            _ => read(),
        };
        let found = self.found(id, answer)?;
        Ok(found.is_some_and(|(key, _)| !key.trim().is_empty()))
    }

    fn found(&self, id: &str, answer: Answer<String>) -> Result<Option<(String, KeyPlace)>> {
        match answer {
            Ok(key) => return Ok(Some((key, KeyPlace::Keyring))),
            Err(Refusal::NoKeyring | Refusal::NoEntry) => {}
            Err(refusal) => return Err(EngineError::new(UNREADABLE, told(refusal))),
        }
        let content = self.read_file();
        let mut content = content.map_err(|error| EngineError::new(UNREADABLE, error.detail))?;
        let key = content.keys.remove(id);
        Ok(key.map(|key| (key, KeyPlace::File)))
    }

    pub async fn set(&self, id: &str, key: &str) -> Result<KeyPlace> {
        let (name, secret) = (id.to_owned(), key.to_owned());
        let write = move |keyring: &dyn Keyring| keyring.write(&name, &secret);
        match self.system.ask(write).await {
            Ok(()) => {
                // An older copy in the file would otherwise stay behind.
                self.change_file(id, None)?;
                return Ok(KeyPlace::Keyring);
            }
            Err(Refusal::NoKeyring) => {
                self.change_file(id, Some(key.to_owned()))?;
                return Ok(KeyPlace::File);
            }
            Err(_) => {}
        }
        // It is there and does not take the key. Windows, for example, has no room
        // for a long one. The file does, but only if no older key stays in the
        // keyring, where it would be found first.
        let before = self.change_file(id, Some(key.to_owned()))?;
        if let Err(error) = self.remove_from_keyring(id).await {
            self.change_file(id, before)?;
            return Err(error);
        }
        Ok(KeyPlace::File)
    }

    /// If the keyring does not answer, nothing is removed.
    pub async fn remove(&self, id: &str) -> Result<()> {
        self.remove_from_keyring(id).await?;
        self.change_file(id, None).map(drop)
    }

    async fn remove_from_keyring(&self, id: &str) -> Result<()> {
        let name = id.to_owned();
        match self.system.ask(move |keyring| keyring.delete(&name)).await {
            Ok(()) | Err(Refusal::NoKeyring | Refusal::NoEntry) => Ok(()),
            Err(refusal) => Err(EngineError::new("keyring_failed", told(refusal))),
        }
    }

    /// Returns what was there before.
    fn change_file(&self, id: &str, key: Option<String>) -> Result<Option<String>> {
        let _alone = self.alone();
        let mut content = self.read_file()?;
        let before = match key.clone() {
            Some(key) => content.keys.insert(id.to_owned(), key),
            None => content.keys.remove(id),
        };
        if before != key {
            write_json(&self.file, &content)?;
        }
        Ok(before)
    }

    fn alone(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read_file(&self) -> Result<Content> {
        // The words about a damaged file can repeat what is in it, and that is keys.
        let place =
            |error: EngineError| EngineError::new(error.code, self.file.display().to_string());
        Ok(read_json(&self.file).map_err(place)?.unwrap_or_default())
    }
}

/// For the details of an error. Never the words of the keyring itself.
fn told(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Refused => "The keyring is locked, or it refused this entry",
        _ => "The keyring did not answer",
    }
}

/// The keyring, asked with some patience.
#[derive(Clone)]
struct System {
    keyring: Option<Arc<dyn Keyring>>,
    /// Since when it has not answered, also after the pauses.
    silent: Arc<Mutex<Option<Instant>>>,
}

impl System {
    /// The keyring library waits for the system, so it runs on its own thread.
    async fn ask<T: Send + 'static>(
        &self,
        action: impl Fn(&dyn Keyring) -> Answer<T> + Send + 'static,
    ) -> Answer<T> {
        let system = self.clone();
        let asked = tokio::task::spawn_blocking(move || system.ask_here(action));
        asked.await.unwrap_or(Err(Refusal::Silent))
    }

    fn ask_here<T>(&self, action: impl Fn(&dyn Keyring) -> Answer<T>) -> Answer<T> {
        let Some(keyring) = self.keyring.as_deref() else {
            return Err(Refusal::NoKeyring);
        };
        let recently = |since: Instant| since.elapsed() < NO_PAUSES_FOR;
        let pauses: &[Duration] = match self.silent().is_some_and(recently) {
            true => &[],
            false => &PAUSES,
        };
        let mut answer = action(keyring);
        for pause in pauses {
            if !matches!(answer, Err(Refusal::Silent)) {
                break;
            }
            std::thread::sleep(*pause);
            answer = action(keyring);
        }
        if !matches!(answer, Err(Refusal::Silent)) {
            *self.silent() = None;
        } else if !pauses.is_empty() {
            tracing::warn!("the keyring does not answer");
            *self.silent() = Some(Instant::now());
        }
        answer
    }

    fn silent(&self) -> MutexGuard<'_, Option<Instant>> {
        self.silent.lock().unwrap_or_else(PoisonError::into_inner)
    }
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
