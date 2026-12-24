//! What is inside of archives.
//!
//! Everything happens in memory and nothing is ever unpacked to the disk, so a
//! name like `../../.bashrc` can do no harm. A few kilobytes can claim to be
//! terabytes, so everything has an end.

mod seven;
mod stream;
mod zip;

use std::io::Read;

use serde::Serialize;

use crate::error::{EngineError, Result};

/// More would only slow the window down.
const MOST_ENTRIES: usize = 20_000;
/// A single file, as everywhere else in the previews.
const LARGEST: u64 = 100_000_000;
/// All files of an archive together.
const MOST_BYTES: u64 = 2_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub folder: bool,
    /// Its content needs a password.
    pub locked: bool,
    /// The same for the same content. `None` where only the password would tell.
    pub checksum: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub kind: &'static str,
    pub entries: Vec<Entry>,
    /// There are more entries than are listed.
    pub truncated: bool,
    /// Some content cannot be read yet, because the password is missing.
    pub locked: bool,
}

/// An archive as it was read from the project.
pub struct Archive {
    /// Name of its file. A packed single file has no other name than this.
    pub name: String,
    pub bytes: Vec<u8>,
    pub password: Option<String>,
}

impl Archive {
    /// A password that does not fit is an error here already, so that nobody
    /// finds out only with the first file.
    pub fn list(&self) -> Result<Listing> {
        let password = self.password.as_deref();
        match &self.bytes[..] {
            bytes if zip::fits(bytes) => zip::list(bytes, password),
            bytes if seven::fits(bytes) => seven::list(bytes, password),
            bytes => stream::list(&self.name, bytes),
        }
    }

    /// The content of one entry.
    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let password = self.password.as_deref();
        match &self.bytes[..] {
            bytes if zip::fits(bytes) => zip::read(bytes, password, path),
            bytes if seven::fits(bytes) => seven::read(bytes, password, path),
            bytes => stream::read(&self.name, bytes, path),
        }
    }
}

fn broken(reason: impl ToString) -> EngineError {
    EngineError::new("archive_unreadable", reason.to_string())
}

fn missing(path: &str) -> EngineError {
    EngineError::new("file_missing", path)
}

fn password_needed() -> EngineError {
    EngineError::code("archive_password_needed")
}

fn password_wrong() -> EngineError {
    EngineError::code("archive_password_wrong")
}

fn endless() -> EngineError {
    EngineError::code("archive_too_large")
}

fn check_size(size: u64) -> Result<()> {
    if size > LARGEST {
        return Err(EngineError::new(
            "too_large",
            format!("{} MB", size / 1_000_000),
        ));
    }
    Ok(())
}

/// Never trusts the size an archive claims for a file.
fn read_all(reader: impl Read) -> std::result::Result<Result<Vec<u8>>, std::io::Error> {
    let mut content = Vec::new();
    reader.take(LARGEST + 1).read_to_end(&mut content)?;
    Ok(check_size(content.len() as u64).map(|()| content))
}

/// One way to write names, whatever system the archive comes from. `None` for
/// the entry that only stands for the top folder.
fn clean(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let name = name.trim_start_matches("./").trim_end_matches('/');
    (!name.is_empty() && name != ".").then(|| name.to_owned())
}

fn checksum(crc: u32) -> String {
    format!("{crc:08x}")
}

fn checksum_of(content: &[u8]) -> String {
    let mut crc = flate2::Crc::new();
    crc.update(content);
    checksum(crc.sum())
}
