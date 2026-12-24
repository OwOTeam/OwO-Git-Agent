//! The whole content of a file at one point, for previews.

use super::Git;
use crate::archive::{Archive, Listing};
use crate::error::{EngineError, Result};

/// The interface keeps both sides in memory, so there has to be an end.
const MAX_BYTES: u64 = 100_000_000;

/// Where to read a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The working folder.
    Folder,
    Staged,
    /// Any branch, tag or commit.
    Commit(String),
}

impl Git {
    pub async fn content(&self, path: &str, place: &Place) -> Result<Vec<u8>> {
        // Also refuses paths that Git would understand in another way.
        let file = self.inside(path)?;
        let missing = |_| EngineError::new("file_missing", path);
        let object = match place {
            Place::Folder => {
                let info = tokio::fs::symlink_metadata(&file).await.map_err(missing)?;
                if !info.is_file() {
                    return Err(EngineError::new("file_missing", path));
                }
                check_size(info.len())?;
                return Ok(tokio::fs::read(&file).await?);
            }
            Place::Staged => format!(":0:{path}"),
            Place::Commit(revision) => format!("{}:{path}", self.resolve(revision).await?),
        };
        let size = self.line(&["cat-file", "-s", &object]).await;
        let size = size.map_err(|_| EngineError::new("file_missing", path))?;
        check_size(size.parse().unwrap_or(0))?;
        self.run(&["cat-file", "blob", &object]).await
    }

    /// The files in an archive.
    pub async fn archive(
        &self,
        path: &str,
        place: &Place,
        password: Option<String>,
    ) -> Result<Listing> {
        let archive = self.open_archive(path, place, password).await?;
        beside(move || archive.list()).await
    }

    /// One file from an archive.
    pub async fn archive_file(
        &self,
        path: &str,
        place: &Place,
        password: Option<String>,
        entry: String,
    ) -> Result<Vec<u8>> {
        let archive = self.open_archive(path, place, password).await?;
        beside(move || archive.read(&entry)).await
    }

    async fn open_archive(
        &self,
        path: &str,
        place: &Place,
        password: Option<String>,
    ) -> Result<Archive> {
        Ok(Archive {
            name: path.rsplit('/').next().unwrap_or(path).to_owned(),
            bytes: self.content(path, place).await?,
            password,
        })
    }
}

/// Unpacking takes a while, and other requests must not wait for it.
async fn beside<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| EngineError::new("archive_unreadable", error.to_string()))?
}

fn check_size(bytes: u64) -> Result<()> {
    if bytes > MAX_BYTES {
        let megabytes = bytes / 1_000_000;
        return Err(EngineError::new("too_large", format!("{megabytes} MB")));
    }
    Ok(())
}
