//! 7z. Its list of names can be encrypted as well.

use std::io::Cursor;

use sevenz_rust2::{ArchiveReader, Error, Password};

use super::{
    Entry, LARGEST, Listing, MOST_BYTES, MOST_ENTRIES, broken, check_size, checksum, clean,
    endless, missing, password_needed, password_wrong,
};
use crate::error::{EngineError, Result};
use crate::measure::Measure;

type Seven<'a> = ArchiveReader<Cursor<&'a [u8]>>;

/// An archive says how much memory it needs, and can say anything.
const MEMORY_KB: usize = 512 * 1024;

pub fn fits(bytes: &[u8]) -> bool {
    bytes.starts_with(b"7z\xbc\xaf\x27\x1c")
}

pub fn list(bytes: &[u8], password: Option<&str>) -> Result<Listing> {
    let mut seven = open(bytes, password)?;
    let archive = seven.archive();
    let mut entries = Vec::new();
    for (index, file) in archive.files.iter().enumerate().take(MOST_ENTRIES) {
        let Some(path) = clean(&file.name) else {
            continue;
        };
        entries.push(Entry {
            path,
            size: file.size,
            folder: file.is_directory,
            locked: file.has_stream && archive.is_file_encrypted(index),
            // An empty file has no content that a sum could be made of.
            checksum: match (file.has_crc, file.has_stream) {
                (true, _) => u32::try_from(file.crc).ok().map(checksum),
                (false, true) => None,
                (false, false) => Some(checksum(0)),
            },
        });
    }
    let truncated = archive.files.len() > MOST_ENTRIES;
    let locked = entries.iter().any(|entry| entry.locked);
    if locked && password.is_some() {
        let smallest = entries.iter().filter(|entry| entry.locked);
        if let Some(entry) = smallest.min_by_key(|entry| entry.size) {
            content(&mut seven, &entry.path, password)?;
        }
    }
    Ok(Listing {
        kind: "7z",
        entries,
        truncated,
        locked: locked && password.is_none(),
    })
}

pub fn read(bytes: &[u8], password: Option<&str>, path: &str) -> Result<Vec<u8>> {
    content(&mut open(bytes, password)?, path, password)
}

fn open<'a>(bytes: &'a [u8], password: Option<&str>) -> Result<Seven<'a>> {
    let with =
        |password| ArchiveReader::new_with_memory_limit(Cursor::new(bytes), password, MEMORY_KB);
    let Some(password) = password else {
        return with(Password::empty()).map_err(|error| refused(error, false));
    };
    with(Password::from(password)).map_err(|error| {
        // Reading the names with a wrong password gives nonsense, which looks
        // like a broken archive.
        let names_locked = matches!(with(Password::empty()), Err(Error::PasswordRequired));
        refused(error, names_locked)
    })
}

fn content(seven: &mut Seven, path: &str, password: Option<&str>) -> Result<Vec<u8>> {
    let (name, locked) = find(seven, path, password, LARGEST)?;
    seven
        .read_file(&name)
        .map_err(|error| refused(error, locked))
}

/// The same without keeping the content.
pub fn measure(bytes: &[u8], password: Option<&str>, path: &str) -> Result<Measure> {
    let mut seven = open(bytes, password)?;
    let (name, locked) = find(&seven, path, password, MOST_BYTES)?;
    let mut measure = None;
    let read = seven.for_each_entries(|entry, reader| {
        if entry.name == name && !entry.is_directory {
            let mut sum = Measure::default();
            std::io::copy(reader, &mut sum)?;
            measure = Some(sum);
        } else {
            // What follows is packed behind it.
            std::io::copy(reader, &mut std::io::sink())?;
        }
        Ok(true)
    });
    read.map_err(|error| refused(error, locked))?;
    measure.ok_or_else(|| missing(path))
}

/// The name a file has in the archive, and whether it needs a password.
fn find(seven: &Seven, path: &str, password: Option<&str>, limit: u64) -> Result<(String, bool)> {
    let archive = seven.archive();
    let found = archive
        .files
        .iter()
        .enumerate()
        .rev()
        .find(|(_, file)| !file.is_directory && clean(&file.name).as_deref() == Some(path));
    let (index, file) = found.ok_or_else(|| missing(path))?;
    check_size(file.size, limit)?;
    // Files packed together can only be read from the first one on.
    let total: u64 = archive
        .files
        .iter()
        .map(|file| file.size)
        .fold(0, u64::saturating_add);
    if archive.is_solid && total > MOST_BYTES {
        return Err(endless());
    }
    let locked = archive.is_file_encrypted(index);
    if locked && password.is_none() {
        return Err(password_needed());
    }
    Ok((file.name.clone(), locked))
}

fn refused(error: Error, locked: bool) -> EngineError {
    match error {
        Error::PasswordRequired => password_needed(),
        Error::MaxMemLimited { .. }
        | Error::EntryLimitExceeded { .. }
        | Error::TotalSizeLimitExceeded { .. } => endless(),
        _ if locked => password_wrong(),
        other => broken(other),
    }
}
