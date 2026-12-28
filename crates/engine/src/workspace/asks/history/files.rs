//! The hook and the service share a data directory. Only the service repairs
//! records. A bad record must neither lock out other projects nor reset a limit.
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::super::random_id;
use super::{EngineError, HOUR, History, Home, LIMIT, Result, State, Workspace, now, seconds};
use crate::store::write_private;
use crate::workspace::locks::ServiceLock;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_ROWS: usize = 100;

impl Workspace {
    pub(in crate::workspace) fn lock_service(home: &Home) -> Result<ServiceLock> {
        fs::create_dir_all(&home.data)?;
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(home.data.join("service.lock"))?;
        file.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => EngineError::code("already_running"),
            TryLockError::Error(error) => error.into(),
        })?;
        Ok(ServiceLock(file))
    }
}

#[cfg(test)]
#[test]
fn closing_the_service_unlocks_even_with_an_inherited_descriptor() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let first = Workspace::lock_service(&home).unwrap();
    let inherited = first.0.try_clone().unwrap();
    drop(first);
    let _next = Workspace::lock_service(&home).unwrap();
    drop(inherited);
}

pub(super) fn recover_one(path: &Path) -> Result<()> {
    let mut history = History::open(path)?;
    history.stop_interrupted();
    history.save(path)
}

// Same envelope as store::read_json, with limits on both input and output.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Saved<T> {
    schema_version: u32,
    content: T,
}

#[derive(Deserialize)]
struct Version {
    schema_version: u32,
}

impl History {
    pub(super) fn open(path: &Path) -> Result<Self> {
        // If the service died between the two renames, complete the second one.
        let pending = path.with_extension("blocked");
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if !pending.try_exists()? {
                    return Ok(Self::default());
                }
                fs::rename(&pending, path)?;
                fs::symlink_metadata(path)?
            }
            Err(error) => return Err(error.into()),
        };
        if !meta.is_file() {
            return Err(EngineError::code("bad_file"));
        }
        let mut bytes = Vec::new();
        if meta.len() <= MAX_BYTES as u64 {
            let file = File::open(path)?;
            (&file).take(MAX_BYTES as u64).read_to_end(&mut bytes)?;
            if file.metadata()?.len() > MAX_BYTES as u64 {
                bytes.clear();
            }
        }
        if let Some(mut history) = Self::decode(&bytes)? {
            history.expire();
            return Ok(history);
        }

        // We cannot prove that any slots remain. Persist the full hour before
        // moving the damaged file so even a restart cannot restore ten slots.
        let mut blocked = History {
            asks: Vec::new(),
            starts: vec![now(); LIMIT],
        };
        blocked.save(&pending)?;
        let backup = path.with_extension(format!("damaged-{}", random_id()?));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
        fs::rename(path, backup)?;
        fs::rename(pending, path)?;
        tracing::warn!("damaged question history saved, questions blocked for an hour");
        Ok(blocked)
    }

    fn decode(bytes: &[u8]) -> Result<Option<Self>> {
        if serde_json::from_slice::<Version>(bytes).is_ok_and(|v| v.schema_version > 1) {
            return Err(EngineError::code("newer_file"));
        }
        let Ok(saved) = serde_json::from_slice::<Saved<Self>>(bytes) else {
            return Ok(None);
        };
        let history = saved.content;
        if saved.schema_version != 1
            || history.asks.len() > MAX_ROWS
            || history.starts.len() > LIMIT
            || history
                .starts
                .iter()
                .any(|time| time.checked_add(HOUR).is_none())
            || history
                .asks
                .iter()
                .any(|one| seconds(&one.started_at).is_none())
        {
            return Ok(None);
        }
        Ok(Some(history))
    }

    fn expire(&mut self) {
        let at = now();
        self.starts.retain(|start| *start > at - HOUR);
        self.asks.retain(|one| {
            one.state == State::Running
                || seconds(&one.started_at).is_some_and(|start| start > at - 30 * 24 * HOUR)
        });
    }

    pub(super) fn save(&mut self, path: &Path) -> Result<()> {
        // Keep all active questions even if the answer being saved was large.
        self.expire();
        loop {
            if self.asks.len() <= MAX_ROWS {
                let bytes = serde_json::to_vec(&Saved {
                    schema_version: 1,
                    content: &*self,
                })
                .map_err(|_| EngineError::code("bad_file"))?;
                if bytes.len() <= MAX_BYTES {
                    return write_private(path, &bytes);
                }
            }
            let oldest = self
                .asks
                .iter()
                .rposition(|one| one.state != State::Running)
                .ok_or_else(|| EngineError::code("bad_file"))?;
            self.asks.remove(oldest);
        }
    }
}
