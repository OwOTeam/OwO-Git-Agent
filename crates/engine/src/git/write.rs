//! Writing files that already have content. The usual way empties the file
//! first, so a full disk or a crash would take away what was in it.

use std::fs::OpenOptions;
use std::io::{Result as IoResult, Write};
use std::path::{Path, PathBuf};

use super::Git;
use crate::error::{EngineError, Result};
use crate::true_path::true_path;

impl Git {
    /// Afterwards either the old or the new content is there, never a part.
    pub(super) async fn write_file(&self, file: PathBuf, content: Vec<u8>) -> Result<()> {
        // Git never lists what is in this folder, not even if it stays behind.
        let hidden = self.git_dir().await?;
        let work = move || replace(&file, &content, &hidden);
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|error| EngineError::new("unexpected", error.to_string()))?
            .map_err(|error| EngineError::new("file_not_written", error.to_string()))
    }
}

fn replace(file: &Path, content: &[u8], hidden: &Path) -> IoResult<()> {
    // A link stays a link, and the file behind it gets the content.
    let Ok(target) = true_path(file) else {
        // There is no old content yet.
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        return std::fs::write(file, content);
    };
    // Exchanging it would also work for a file that must not be changed.
    OpenOptions::new().write(true).open(&target)?;
    let folder = target.parent().unwrap_or(hidden);
    // The folder of Git can be on another disk, or must not be changed.
    exchange(&target, content, hidden).or_else(|_| exchange(&target, content, folder))
}

/// The new file is removed again if anything fails.
fn exchange(target: &Path, content: &[u8], folder: &Path) -> IoResult<()> {
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(content)?;
    let info = target.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, fchown};
        // Only the administrator can give a file to somebody else.
        let _ = fchown(new.as_file(), Some(info.uid()), Some(info.gid()))
            .or_else(|_| fchown(new.as_file(), None, Some(info.gid())));
    }
    new.as_file().set_permissions(info.permissions())?;
    new.as_file().sync_all()?;
    new.persist(target).map_err(|error| error.error)?;
    Ok(())
}
