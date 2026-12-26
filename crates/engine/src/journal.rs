//! Files with one line for each thing that happened, one file per month.
//! Adding a line is cheap, and only the months that are asked for are read.

use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use owo_git_domain::time::rfc3339;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Result;

pub struct Journal {
    folder: PathBuf,
}

/// Also true for an empty file.
fn ends_a_line(file: &mut std::fs::File) -> std::io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(true);
    }
    let mut last = [0];
    file.seek(SeekFrom::End(-1))?;
    file.read_exact(&mut last)?;
    Ok(last == *b"\n")
}

impl Journal {
    pub fn new(folder: PathBuf) -> Self {
        Journal { folder }
    }

    /// The caller takes care that two lines are not written at the same time.
    pub fn add(&self, at: i64, entry: &impl Serialize) -> Result<()> {
        let mut line = serde_json::to_vec(entry).map_err(std::io::Error::from)?;
        line.push(b'\n');
        std::fs::create_dir_all(&self.folder)?;
        let file = self.folder.join(format!("{}.jsonl", month(at)));
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true).read(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(file)?;
        // The disk was full, for example. Only that line is lost, and not this
        // one with it.
        if !ends_a_line(&mut file)? {
            line.insert(0, b'\n');
        }
        Ok(file.write_all(&line)?)
    }

    /// Waits until the months of these moments are on the disk for good. Without
    /// it, a power cut can take what was added in the last seconds.
    pub fn sync(&self, moments: &[i64]) -> Result<()> {
        let months: BTreeSet<String> = moments.iter().map(|at| month(*at)).collect();
        for month in &months {
            let file = self.folder.join(format!("{month}.jsonl"));
            // Windows only does it for a file that may be written to.
            let file = std::fs::OpenOptions::new().append(true).open(file)?;
            file.sync_all()?;
        }
        // Their folder keeps the names of new files.
        #[cfg(unix)]
        if !months.is_empty() {
            std::fs::File::open(&self.folder)?.sync_all()?;
        }
        Ok(())
    }

    /// Everything from one moment to another, oldest first. `at` tells when an
    /// entry happened.
    pub fn between<T: DeserializeOwned>(
        &self,
        from: i64,
        to: i64,
        at: fn(&T) -> i64,
    ) -> Result<Vec<T>> {
        let (first, last) = (month(from), month(to));
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&self.folder).into_iter().flatten() {
            let path = entry?.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let wanted = *first <= *name && *name <= *last;
            if wanted && path.extension().is_some_and(|ending| ending == "jsonl") {
                files.push(path);
            }
        }
        files.sort();
        let mut entries = Vec::new();
        let mut damaged = 0;
        for file in files {
            for line in String::from_utf8_lossy(&std::fs::read(file)?).lines() {
                match serde_json::from_str::<T>(line) {
                    Ok(entry) if (from..to).contains(&at(&entry)) => entries.push(entry),
                    Ok(_) => {}
                    // The computer went off while it was written, for example.
                    Err(_) => damaged += 1,
                }
            }
        }
        if damaged > 0 {
            tracing::warn!(damaged, "lines of a journal skipped");
        }
        Ok(entries)
    }

    /// Deletes the months that lie completely before a moment.
    pub fn forget_before(&self, at: i64) {
        let first = format!("{}.jsonl", month(at));
        for entry in std::fs::read_dir(&self.folder).into_iter().flatten() {
            let Ok(entry) = entry else { continue };
            let name = entry.file_name();
            let old = *name.to_string_lossy() < *first;
            if old
                && entry
                    .path()
                    .extension()
                    .is_some_and(|ending| ending == "jsonl")
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// `2026-12`, in UTC.
fn month(at: i64) -> String {
    rfc3339(at)[..7].to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn a_line_that_was_cut_off_does_not_take_the_next_one_with_it() {
        let folder = tempfile::tempdir().unwrap();
        let journal = Journal::new(folder.path().to_owned());
        let all = || -> Vec<i64> {
            let read = journal.between(0, 1000, |one: &Value| one["at"].as_i64().unwrap_or(0));
            let read: Vec<Value> = read.unwrap();
            read.iter().filter_map(|one| one["at"].as_i64()).collect()
        };
        journal.add(1, &json!({ "at": 1 })).unwrap();
        let file = folder.path().join("1970-01.jsonl");
        let whole = std::fs::read(&file).unwrap();
        // The disk was full.
        std::fs::write(&file, [&whole[..], b"{\"at\":2,\"mod"].concat()).unwrap();
        journal.add(3, &json!({ "at": 3 })).unwrap();
        journal.add(4, &json!({ "at": 4 })).unwrap();
        assert_eq!(all(), [1, 3, 4]);
        let text = std::fs::read_to_string(file).unwrap();
        assert!(!text.contains("\n\n") && text.ends_with('\n'), "{text}");
    }
}
