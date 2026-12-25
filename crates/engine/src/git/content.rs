//! The whole content of a file at one point, for previews.

use std::path::PathBuf;

use owo_git_domain::media::is_media;
use tokio::io::AsyncReadExt;

use super::Git;
use super::run::pour;
use crate::archive::{Archive, Listing};
use crate::error::{EngineError, Result};
use crate::measure::{Facts, Measure};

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

enum Source {
    File(PathBuf),
    /// Name of an object of Git.
    Object(String),
}

impl Git {
    pub async fn content(&self, path: &str, place: &Place) -> Result<Vec<u8>> {
        let (source, size) = self.source(path, place).await?;
        check_size(size)?;
        match source {
            Source::File(file) => Ok(tokio::fs::read(&file).await?),
            Source::Object(object) => self.run(&["cat-file", "blob", &object]).await,
        }
    }

    /// Size and, if wanted, checksum. There is no limit, as nothing is kept.
    pub async fn facts(&self, path: &str, place: &Place, md5: bool) -> Result<Facts> {
        let (source, size) = self.source(path, place).await?;
        if !md5 {
            return Ok(Facts { size, md5: None });
        }
        let mut measure = Measure::default();
        match source {
            Source::File(file) => {
                let mut file = tokio::fs::File::open(&file).await?;
                pour(&mut file, &mut measure).await?;
            }
            Source::Object(object) => {
                self.stream(&["cat-file", "blob", &object], None, &mut measure)
                    .await?;
            }
        }
        Ok(measure.facts())
    }

    /// A sound or film of the working folder, to be opened by the player of the
    /// system. Everything else is refused: opening a file could also run it.
    pub async fn media_file(&self, path: &str) -> Result<PathBuf> {
        let file = self.inside(path)?;
        if !is_media(path) {
            return Err(EngineError::new("bad_path", path));
        }
        self.real_folder(path).await?;
        // A link could have a harmless name and lead to a program.
        match tokio::fs::symlink_metadata(&file).await {
            Ok(info) if info.is_file() => Ok(file),
            _ => Err(EngineError::new("file_missing", path)),
        }
    }

    /// A file of the working folder that Git may also ignore. `None` if there is
    /// none. A link is refused, as it could lead out of the project.
    pub async fn small_file(&self, path: &str, most: u64) -> Result<Option<Vec<u8>>> {
        let file = self.inside(path)?;
        self.real_folder(path).await?;
        match tokio::fs::symlink_metadata(&file).await {
            Ok(info) if info.is_file() => {}
            Ok(_) => return Err(EngineError::new("bad_path", path)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        let mut bytes = Vec::new();
        // It could grow meanwhile, so the size is counted and not asked for.
        let mut reader = tokio::fs::File::open(&file).await?.take(most + 1);
        reader.read_to_end(&mut bytes).await?;
        if bytes.len() as u64 > most {
            return Err(EngineError::new("too_large", path));
        }
        Ok(Some(bytes))
    }

    /// Finds a file and tells its size, before anything of it is read.
    async fn source(&self, path: &str, place: &Place) -> Result<(Source, u64)> {
        // Also refuses paths that Git would understand in another way.
        let file = self.inside(path)?;
        let missing = || EngineError::new("file_missing", path);
        let object = match place {
            Place::Folder => {
                let info = tokio::fs::symlink_metadata(&file).await;
                let info = info.map_err(|_| missing())?;
                if !info.is_file() {
                    return Err(missing());
                }
                return Ok((Source::File(file), info.len()));
            }
            Place::Staged => format!(":0:{path}"),
            Place::Commit(revision) => format!("{}:{path}", self.resolve(revision).await?),
        };
        let size = self.line(&["cat-file", "-s", &object]).await;
        let size = size.map_err(|_| missing())?.parse().unwrap_or(0);
        Ok((Source::Object(object), size))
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

    /// Like `facts`, for one file from an archive.
    pub async fn archive_facts(
        &self,
        path: &str,
        place: &Place,
        password: Option<String>,
        entry: String,
        md5: bool,
    ) -> Result<Facts> {
        let archive = self.open_archive(path, place, password).await?;
        beside(move || archive.facts(&entry, md5)).await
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
