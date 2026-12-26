//! Records only grow at their end, and one that is written to right now can
//! have a hundred megabytes. So whoever has understood a file stays in memory
//! and only reads what is new.

use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use owo_git_domain::diff::fingerprint;

use super::{Entry, each_line_of, open};

/// So many bytes in front of the place have to be the same as before.
/// Otherwise it is another file with the same name.
const COMPARED: u64 = 256;

/// How far a file was read, and what was understood until then.
pub(super) struct Mark<R> {
    pub at: u64,
    /// Check sum of what stands in front of it. It may be kept on the disk, and
    /// words may not.
    pub before: String,
    pub reader: R,
}

/// What came of reading a file.
pub(super) struct Way<R> {
    pub reader: R,
    /// Whether it was read to its end.
    pub whole: bool,
    /// `None` if it is packed, and so does not grow.
    pub mark: Option<Mark<R>>,
}

/// Everything known about one file.
struct Slot<R, T> {
    entry: Option<Entry>,
    mark: Option<Mark<R>>,
    made: Option<T>,
}

/// Whoever reads the file holds it.
type Shared<R, T> = Arc<Mutex<Slot<R, T>>>;

/// One file, and when somebody wanted to know about it last.
struct File<R, T> {
    slot: Shared<R, T>,
    used: Instant,
}

/// What readers of the type `R` made of the files.
pub(super) struct Kept<R, T>(Mutex<HashMap<PathBuf, File<R, T>>>);

impl<R, T> Default for Kept<R, T> {
    fn default() -> Self {
        Kept(Mutex::default())
    }
}

impl<R: Clone, T: Clone> Kept<R, T> {
    /// Does not wait for somebody who is reading the file.
    pub fn known(&self, entry: &Entry) -> Option<T> {
        let slot = {
            let mut all = lock(&self.0);
            let file = all.get_mut(&entry.path)?;
            file.used = Instant::now();
            file.slot.clone()
        };
        let slot = slot.try_lock().ok()?;
        let is_same = slot.entry.as_ref() == Some(entry);
        slot.made.clone().filter(|_| is_same)
    }

    /// Two who want the same file read it once. `line` returns `false` if the
    /// rest is of no interest, and then nothing is kept.
    pub fn read(
        &self,
        entry: &Entry,
        start: R,
        line: impl FnMut(&mut R, &str) -> bool,
        make: impl FnOnce(R) -> T,
    ) -> io::Result<T> {
        let slot = self.slot(&entry.path);
        let mut slot = lock(&slot);
        if slot.entry.as_ref() == Some(entry)
            && let Some(made) = &slot.made
        {
            return Ok(made.clone());
        }
        let way = read_on(&entry.path, start, slot.mark.take(), line)?;
        let made = make(way.reader);
        slot.entry = way.whole.then(|| entry.clone());
        slot.made = way.whole.then(|| made.clone());
        slot.mark = way.mark;
        Ok(made)
    }

    fn slot(&self, path: &Path) -> Shared<R, T> {
        let empty = || Slot {
            entry: None,
            mark: None,
            made: None,
        };
        let now = Instant::now();
        let mut all = lock(&self.0);
        let file = all.entry(path.to_owned()).or_insert_with(|| File {
            slot: Arc::new(Mutex::new(empty())),
            used: now,
        });
        file.used = now;
        file.slot.clone()
    }

    /// Whoever is reading one of them just now still gets to its end. Returns
    /// how many files these were.
    pub fn forget_unused(&self, after: Duration) -> usize {
        let mut all = lock(&self.0);
        let before = all.len();
        all.retain(|_, file| file.used.elapsed() < after);
        before - all.len()
    }

    /// Also what lies in the folder of the same name: the helpers.
    pub fn forget(&self, path: &Path) {
        let beside = path.with_extension("");
        lock(&self.0).retain(|known, _| known != path && !known.starts_with(&beside));
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn read_on<R: Clone>(
    path: &Path,
    start: R,
    mark: Option<Mark<R>>,
    mut line: impl FnMut(&mut R, &str) -> bool,
) -> io::Result<Way<R>> {
    let mut whole = true;
    if path.extension().is_some_and(|ending| ending == "zst") {
        let mut reader = start;
        each_line_of(path, |text| {
            whole = line(&mut reader, text);
            whole
        })?;
        let mark = None;
        return Ok(Way {
            reader,
            whole,
            mark,
        });
    }
    let mut file = open(path)?;
    let mark = mark.filter(|mark| mark.fits(&mut file).unwrap_or(false));
    let (mut at, mut reader) = mark.map_or((0, start), |mark| (mark.at, mark.reader));
    file.seek(SeekFrom::Start(at))?;
    let mut input = BufReader::with_capacity(256 * 1024, &file);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let count = input.read_until(b'\n', &mut bytes)?;
        // The last line may be half written. It is read again the next time.
        let known = (!bytes.ends_with(b"\n")).then(|| reader.clone());
        if let Ok(text) = std::str::from_utf8(&bytes)
            && count > 0
        {
            whole = line(&mut reader, text);
        }
        if !whole {
            let mark = None;
            return Ok(Way {
                reader,
                whole,
                mark,
            });
        }
        if let Some(known) = known {
            let before = before(&mut file, at)?;
            let mark = Some(Mark {
                at,
                before,
                reader: known,
            });
            return Ok(Way {
                reader,
                whole,
                mark,
            });
        }
        at += count as u64;
    }
}

impl<R> Mark<R> {
    fn fits(&self, file: &mut fs::File) -> io::Result<bool> {
        Ok(file.metadata()?.len() >= self.at && before(file, self.at)? == self.before)
    }
}

/// Check sum of the last bytes in front of a place.
fn before(file: &mut fs::File, at: u64) -> io::Result<String> {
    let start = at.saturating_sub(COMPARED);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(at - start).read_to_end(&mut bytes)?;
    Ok(fingerprint(&bytes))
}

#[cfg(test)]
mod tests;
