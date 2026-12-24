//! ZIP and everything that is a ZIP with another name, such as `.jar`.

use std::io::Cursor;

use encoding_rs::GB18030;
use zip::ZipArchive;
use zip::result::ZipError;

use super::{
    Entry, LARGEST, Listing, MOST_BYTES, MOST_ENTRIES, Unpacked, broken, check_size, checksum,
    checksum_of, clean, endless, missing, password_needed, password_wrong, read_all,
};
use crate::error::{EngineError, Result};

type Zip<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// An empty archive consists of its end only.
pub fn fits(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

pub fn list(bytes: &[u8], password: Option<&str>) -> Result<Listing> {
    let mut zip: Zip = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    let mut entries = Vec::new();
    // Position in the archive of every entry that is listed.
    let mut places = Vec::new();
    for index in 0..zip.len().min(MOST_ENTRIES) {
        let entry = zip.by_index_data(index).map_err(broken)?;
        let Some(path) = name(entry.name_raw(), &entry.name().unwrap_or_default()) else {
            continue;
        };
        // The stronger encryption leaves the sum out, because it tells
        // something about the content.
        let unknown = entry.encrypted() && entry.crc32() == 0 && entry.size() > 0;
        entries.push(Entry {
            path,
            size: entry.size(),
            folder: entry.is_dir(),
            locked: entry.encrypted(),
            checksum: (!unknown).then(|| checksum(entry.crc32())),
        });
        places.push(index);
    }
    let locked = entries.iter().any(|entry| entry.locked);
    if locked && let Some(password) = password {
        check_password(&mut zip, &entries, &places, password)?;
        add_checksums(&mut zip, &mut entries, &places, password)?;
    }
    Ok(Listing {
        kind: "zip",
        entries,
        truncated: zip.len() > MOST_ENTRIES,
        locked: locked && password.is_none(),
    })
}

pub fn read<T: Unpacked>(bytes: &[u8], password: Option<&str>, path: &str) -> Result<T> {
    let mut zip: Zip = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    let index = (0..zip.len()).rev().find(|index| {
        zip.by_index_data(*index).is_ok_and(|entry| {
            let shown = name(entry.name_raw(), &entry.name().unwrap_or_default());
            shown.as_deref() == Some(path)
        })
    });
    content(&mut zip, index.ok_or_else(|| missing(path))?, password)
}

fn content<T: Unpacked>(zip: &mut Zip, index: usize, password: Option<&str>) -> Result<T> {
    let entry = zip.by_index_data(index).map_err(broken)?;
    check_size(entry.size(), T::LIMIT)?;
    let locked = entry.encrypted();
    let refused = |error: ZipError| match error {
        ZipError::InvalidPassword => password_wrong(),
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => password_needed(),
        other => broken(other),
    };
    let file = match password.filter(|_| locked) {
        Some(password) => zip.by_index_decrypt(index, password.as_bytes()),
        None => zip.by_index(index),
    };
    // The older encryption notices a wrong password only at the end.
    read_all(file.map_err(refused)?).map_err(|error| {
        if locked {
            password_wrong()
        } else {
            broken(error)
        }
    })?
}

/// With the smallest file, because that is the quickest.
fn check_password(
    zip: &mut Zip,
    entries: &[Entry],
    places: &[usize],
    password: &str,
) -> Result<()> {
    let smallest = entries
        .iter()
        .zip(places)
        .filter(|(entry, _)| entry.locked && entry.size > 0)
        .min_by_key(|(entry, _)| entry.size);
    if let Some((_, index)) = smallest {
        content::<Vec<u8>>(zip, *index, Some(password))?;
    }
    Ok(())
}

fn add_checksums(
    zip: &mut Zip,
    entries: &mut [Entry],
    places: &[usize],
    password: &str,
) -> Result<()> {
    let mut total = 0;
    for (entry, index) in entries.iter_mut().zip(places) {
        if entry.checksum.is_some() || entry.size > LARGEST {
            continue;
        }
        total += entry.size;
        if total > MOST_BYTES {
            return Err(endless());
        }
        // Files can have passwords of their own. Those stay unknown.
        match content::<Vec<u8>>(zip, *index, Some(password)) {
            Ok(content) => entry.checksum = Some(checksum_of(&content)),
            Err(EngineError {
                code: "archive_password_wrong",
                ..
            }) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Older programs write names in the encoding of their system and do not say
/// which. UTF-8 and Chinese can be recognized; the rest is read as in DOS.
fn name(raw: &[u8], dos: &str) -> Option<String> {
    if let Ok(name) = std::str::from_utf8(raw) {
        return clean(name);
    }
    // The usual Chinese letters are pairs of high bytes. Letters such as "ü"
    // stand alone, or were low in DOS.
    let pairs = raw
        .split(u8::is_ascii)
        .all(|run| run.len() % 2 == 0 && run.iter().all(|byte| *byte >= 0xa1));
    if pairs && let Some(name) = GB18030.decode_without_bom_handling_and_without_replacement(raw) {
        return clean(&name);
    }
    clean(dos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_of_older_programs() {
        let (chinese, _, _) = GB18030.encode("文档/说明.txt");
        assert_eq!(name(&chinese, "?").as_deref(), Some("文档/说明.txt"));
        assert_eq!(
            name("Grüße.txt".as_bytes(), "?").as_deref(),
            Some("Grüße.txt")
        );
        // "ü" as DOS wrote it, and as Windows did
        assert_eq!(
            name(b"Gr\x81n.txt", "Grün.txt").as_deref(),
            Some("Grün.txt")
        );
        assert_eq!(
            name(b"Gr\xfcn.txt", "Gr?n.txt").as_deref(),
            Some("Gr?n.txt")
        );
        assert_eq!(name(b"a\\b.txt", "?").as_deref(), Some("a/b.txt"));
        assert_eq!(name(b"./", "?"), None);
    }
}
