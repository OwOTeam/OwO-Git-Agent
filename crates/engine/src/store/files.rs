//! Where files live and how they are written.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{EngineError, Result};

/// Folders for settings and data.
#[derive(Debug, Clone)]
pub struct Home {
    pub config: PathBuf,
    pub data: PathBuf,
    /// Set through `OWO_GIT_AGENT_HOME`. Keys then stay in this folder instead
    /// of the system keyring, so a test never touches the real one.
    pub isolated: bool,
}

impl Home {
    pub fn locate() -> Result<Self> {
        if let Some(folder) = std::env::var_os("OWO_GIT_AGENT_HOME") {
            return Ok(Home::isolated_in(folder));
        }
        let folders = directories::ProjectDirs::from("", "", "owo-git-agent")
            .ok_or_else(|| EngineError::code("no_home_folder"))?;
        Ok(Home {
            config: folders.config_dir().to_path_buf(),
            data: folders.data_dir().to_path_buf(),
            isolated: false,
        })
    }

    pub fn isolated_in(folder: impl Into<PathBuf>) -> Self {
        let folder = folder.into();
        Home {
            config: folder.clone(),
            data: folder,
            isolated: true,
        }
    }
}

/// Every file starts with a version, so that a later release can convert it.
/// Unknown fields are an error: silently dropping them would lose data.
#[derive(serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Versioned<T> {
    schema_version: u32,
    content: T,
}

/// Read before the content, whose shape depends on it.
#[derive(serde::Deserialize)]
struct Version {
    schema_version: u32,
}

const SCHEMA_VERSION: u32 = 1;

/// Returns `None` if the file does not exist. A damaged file is an error: it
/// must not be mistaken for an empty one and overwritten.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let damaged = |error: serde_json::Error| {
        EngineError::new("bad_file", format!("{}: {error}", path.display()))
    };
    let version: Version = serde_json::from_slice(&bytes).map_err(damaged)?;
    if version.schema_version > SCHEMA_VERSION {
        return Err(EngineError::new("newer_file", path.display().to_string()));
    }
    // Older versions will be converted here, one step at a time.
    let file: Versioned<T> = serde_json::from_slice(&bytes).map_err(damaged)?;
    Ok(Some(file.content))
}

pub fn write_json<T: Serialize>(path: &Path, content: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(&Versioned {
        schema_version: SCHEMA_VERSION,
        content,
    })
    .map_err(|error| EngineError::new("bad_file", error.to_string()))?;
    write_private(path, &bytes)
}

/// Writes next to the target and then renames, so a crash leaves either the
/// old or the new file. Only the owner can read it.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| EngineError::code("no_home_folder"))?;
    std::fs::create_dir_all(folder)?;
    // `NamedTempFile` is created with mode 0600 on Unix.
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}
