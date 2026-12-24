//! The whole content of a file at one point, for previews.

use super::Git;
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
}

fn check_size(bytes: u64) -> Result<()> {
    if bytes > MAX_BYTES {
        let megabytes = bytes / 1_000_000;
        return Err(EngineError::new("too_large", format!("{megabytes} MB")));
    }
    Ok(())
}
