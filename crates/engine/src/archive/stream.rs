//! TAR, alone or packed, and single packed files such as `notes.txt.gz`. None
//! of them knows passwords.

use std::io::{self, Cursor, ErrorKind, Read};

use lzma_rust2::XzReader;
use ruzstd::decoding::StreamingDecoder;

use super::{
    Entry, Listing, MOST_BYTES, MOST_ENTRIES, Unpacked, broken, checksum, checksum_of, clean,
    endless, missing, read_all,
};
use crate::error::{EngineError, Result};

/// The start of a file says how much memory unpacking needs, and can say anything.
const MEMORY_KB: u32 = 512 * 1024;
/// Size of a header, and of the pieces a TAR consists of.
const BLOCK: usize = 512;

pub fn list(name: &str, bytes: &[u8]) -> Result<Listing> {
    let (kind, reader) = unpack(bytes)?;
    let (is_tar, reader) = look(name, reader)?;
    if !is_tar {
        if kind == "tar" {
            return Err(broken("not an archive"));
        }
        let (size, sum) = measure(reader)?;
        let entry = Entry {
            path: inner_name(name),
            size,
            folder: false,
            locked: false,
            checksum: Some(checksum(sum)),
        };
        return Ok(listing(kind, vec![entry], false));
    }
    let mut entries: Vec<Entry> = Vec::new();
    let mut archive = tar::Archive::new(reader);
    for item in archive.entries().map_err(refused)? {
        let item = item.map_err(refused)?;
        let Some(path) = shown(&item) else { continue };
        if entries.len() == MOST_ENTRIES {
            return Ok(listing(kind, entries, true));
        }
        let folder = item.header().entry_type().is_dir();
        let (size, sum) = match item.link_name_bytes() {
            // A link is what it points at.
            Some(target) => (0, checksum_of(&target)),
            None => {
                let (size, sum) = measure(item)?;
                (size, checksum(sum))
            }
        };
        entries.push(Entry {
            path,
            size,
            folder,
            locked: false,
            checksum: Some(sum),
        });
    }
    Ok(listing(kind, entries, false))
}

pub fn read<T: Unpacked>(name: &str, bytes: &[u8], path: &str) -> Result<T> {
    let (_, reader) = unpack(bytes)?;
    let (is_tar, reader) = look(name, reader)?;
    if !is_tar {
        return read_all(reader).map_err(refused)?;
    }
    let mut found = None;
    for item in tar::Archive::new(reader).entries().map_err(refused)? {
        let item = item.map_err(refused)?;
        // The last one counts: files are replaced by adding them again.
        if shown(&item).as_deref() == Some(path) {
            found = Some(match item.link_name_bytes() {
                Some(target) => read_all(&target[..]).map_err(refused)??,
                None => read_all(item).map_err(refused)??,
            });
        }
    }
    found.ok_or_else(|| missing(path))
}

fn listing(kind: &'static str, entries: Vec<Entry>, truncated: bool) -> Listing {
    Listing {
        kind,
        entries,
        truncated,
        locked: false,
    }
}

type Stream<'a> = Box<dyn Read + 'a>;

/// Recognizes the packing by the first bytes, never by the name.
fn unpack(bytes: &[u8]) -> Result<(&'static str, Stream<'_>)> {
    let source = Cursor::new(bytes);
    let (kind, reader): (_, Stream) = match bytes {
        [0x1f, 0x8b, ..] => ("gz", Box::new(flate2::read::MultiGzDecoder::new(source))),
        [b'B', b'Z', b'h', ..] => ("bz2", Box::new(bzip2::read::MultiBzDecoder::new(source))),
        [0xfd, b'7', b'z', b'X', b'Z', 0, ..] => (
            "xz",
            Box::new(XzReader::new_mem_limit(source, true, MEMORY_KB)),
        ),
        [0x28, 0xb5, 0x2f, 0xfd, ..] => {
            let decoder = StreamingDecoder::new(source).map_err(broken)?;
            ("zst", Box::new(decoder))
        }
        _ if bytes.starts_with(b"version https://git-lfs") => return Err(broken("git-lfs")),
        _ => ("tar", Box::new(source)),
    };
    let left = MOST_BYTES;
    Ok((kind, Box::new(Limited { reader, left })))
}

/// Whether there is a TAR inside. Gives back everything it read.
fn look<'a>(name: &str, mut reader: Stream<'a>) -> Result<(bool, Stream<'a>)> {
    let mut start = Vec::new();
    let head = &mut reader.by_ref().take(BLOCK as u64);
    head.read_to_end(&mut start).map_err(refused)?;
    let marked = start.get(257..262) == Some(b"ustar");
    // Very old ones and empty ones have no mark.
    let name = name.to_lowercase();
    let named = name.contains(".tar")
        || [".tgz", ".tbz2", ".txz", ".tzst"]
            .iter()
            .any(|ending| name.ends_with(ending));
    let is_tar = start.len() == BLOCK && (marked || named);
    Ok((is_tar, Box::new(Cursor::new(start).chain(reader))))
}

/// `notes.txt` for `notes.txt.gz`.
fn inner_name(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((inner, _)) if !inner.is_empty() => inner.to_owned(),
        _ => name.to_owned(),
    }
}

/// The path of an entry, unless it only describes others.
fn shown<R: Read>(item: &tar::Entry<R>) -> Option<String> {
    let kind = item.header().entry_type();
    if kind.is_pax_global_extensions() || kind.is_pax_local_extensions() {
        return None;
    }
    clean(&String::from_utf8_lossy(&item.path_bytes()))
}

fn measure(mut reader: impl Read) -> Result<(u64, u32)> {
    let mut crc = flate2::Crc::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut size = 0;
    loop {
        match reader.read(&mut buffer).map_err(refused)? {
            0 => return Ok((size, crc.sum())),
            count => {
                size += count as u64;
                crc.update(&buffer[..count]);
            }
        }
    }
}

/// An error instead of a silent end, so that nobody takes a part for the whole.
struct Limited<R> {
    reader: R,
    left: u64,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.reader.read(buffer)?;
        self.left = self
            .left
            .checked_sub(count as u64)
            .ok_or(ErrorKind::FileTooLarge)?;
        Ok(count)
    }
}

fn refused(error: io::Error) -> EngineError {
    match error.kind() {
        ErrorKind::FileTooLarge => endless(),
        _ => broken(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_endless_stream_is_an_error_and_not_a_silent_end() {
        let endless = Limited {
            reader: io::repeat(0),
            left: 200_000,
        };
        assert_eq!(measure(endless).unwrap_err().code, "archive_too_large");
        let short = Limited {
            reader: io::repeat(0).take(200_000),
            left: 200_000,
        };
        assert_eq!(measure(short).unwrap().0, 200_000);
        // It also comes through where a TAR is read from it.
        let mut start = vec![0; BLOCK];
        start[257..262].copy_from_slice(b"ustar");
        let reader = Limited {
            reader: Cursor::new(start),
            left: 100,
        };
        let mut archive = tar::Archive::new(reader);
        let error = archive.entries().unwrap().next().unwrap();
        assert_eq!(refused(error.err().unwrap()).code, "archive_too_large");
    }
}
