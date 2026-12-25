//! The line in which heavy work waits, shared by all programs of the user.
//!
//! It is a file in the data folder, so it works without the service. Every
//! waiting program holds a lock on a file of its own. However it ends, the
//! system lets go of the lock, and the next one who looks clears the place.
//! For Go readers: `File::lock` is `syscall.Flock`, and a `File` that goes out
//! of scope is closed, as with `defer file.Close()`.

mod place;
mod program;
mod run;
mod signals;
mod tree;

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use owo_git_domain::queue::{Queue, Run, Ticket, Turn, expected, outlook};

pub use owo_git_domain::queue::{Outlook, Stop};
pub use place::Request;
pub use program::program;
pub use run::{Ending, INSIDE, Notice};

use crate::error::{EngineError, Result};
use crate::journal::Journal;
use crate::keyed::new_key;
use crate::store::{Home, read_json, write_json, write_private};

/// Two heavy commands at once take longer than one after the other.
const AT_ONCE: usize = 1;
/// Nobody holds the line for longer than it takes to write a small file.
const PATIENCE: Duration = Duration::from_secs(10);
/// A command whose program is gone keeps its place for so long at most.
const LEFT_BEHIND: i64 = 60 * 60;
const KEPT_DAYS: i64 = 90;
const DAY: i64 = 24 * 60 * 60;

pub struct Line {
    folder: PathBuf,
}

/// A place in the line. The system gives it back when this program ends.
struct Held {
    id: u64,
    _lock: File,
}

impl Line {
    pub fn of(home: &Home) -> Self {
        Line {
            folder: home.data.join("queue"),
        }
    }

    /// Everybody in the line, and what to expect.
    pub fn look(&self) -> Result<(Queue, Vec<Outlook>)> {
        self.change(|queue| {
            let outlook = outlook(queue, now(), AT_ONCE);
            Ok((queue.clone(), outlook))
        })
    }

    /// The program that waits or runs the command sees this and ends it. So
    /// nobody has to end a process of somebody else.
    pub fn cancel(&self, id: u64) -> Result<()> {
        self.change(|queue| match queue.cancel(id) {
            true => Ok(()),
            false => Err(EngineError::new("queue_gone", id.to_string())),
        })
    }

    /// Whether a command that belongs to the line runs with this number.
    fn runs(&self, id: u64) -> bool {
        let queue = self.read().unwrap_or_default();
        queue.find(id).is_some_and(Ticket::runs)
    }

    fn enter(&self, ticket: Ticket) -> Result<Held> {
        self.change(|queue| {
            let id = queue.enter(ticket);
            let lock = open(&self.lock_of(id))?;
            lock.try_lock().map_err(|error| match error {
                TryLockError::WouldBlock => EngineError::new("queue_busy", id.to_string()),
                TryLockError::Error(error) => error.into(),
            })?;
            Ok(Held { id, _lock: lock })
        })
    }

    fn visit(&self, held: &Held) -> Result<(Turn, Option<Outlook>)> {
        self.change(|queue| {
            let turn = queue.visit(held.id, now(), AT_ONCE);
            let mut all = outlook(queue, now(), AT_ONCE).into_iter();
            Ok((turn, all.find(|outlook| outlook.id == held.id)))
        })
    }

    /// The next one may start. What is remembered of the run helps to say how
    /// long the same command takes.
    fn leave(&self, held: Held, run: Option<&Run>) -> Result<()> {
        self.change(|queue| {
            queue.leave(held.id);
            let _ = std::fs::remove_file(self.lock_of(held.id));
            let Some(run) = run else { return Ok(()) };
            let runs = self.runs_of_all();
            runs.forget_before(run.at - KEPT_DAYS * DAY);
            runs.add(run.at, run)
        })
    }

    fn expected(&self, digest: &str) -> Option<i64> {
        let (from, to) = (now() - KEPT_DAYS * DAY, now() + DAY);
        let runs = self.runs_of_all().between(from, to, |run: &Run| run.at);
        let runs = runs.unwrap_or_default();
        expected(runs.iter().filter(|run| run.digest == digest))
    }

    fn runs_of_all(&self) -> Journal {
        Journal::new(self.folder.join("runs"))
    }

    /// Made once for this computer.
    fn key(&self) -> Result<Vec<u8>> {
        let path = self.folder.join("key");
        self.change(|_| match std::fs::read(&path) {
            Ok(key) if !key.is_empty() => Ok(key),
            _ => {
                let key = new_key()?.into_bytes();
                write_private(&path, &key)?;
                Ok(key)
            }
        })
    }

    /// Changes the line while nobody else can. Nothing is written if the work
    /// fails or changes nothing.
    fn change<T>(&self, work: impl FnOnce(&mut Queue) -> Result<T>) -> Result<T> {
        private_folder(&self.folder)?;
        // Closing the file lets go of the lock.
        let _lock = hold(&self.folder.join("lock"))?;
        let before = self.read()?;
        let mut queue = before.clone();
        self.clear(&mut queue);
        let result = work(&mut queue)?;
        if queue != before {
            write_json(&self.folder.join("queue.json"), &queue)?;
        }
        Ok(result)
    }

    /// Renamed as a whole when it changes, so it is never half written.
    fn read(&self) -> Result<Queue> {
        Ok(read_json(&self.folder.join("queue.json"))?.unwrap_or_default())
    }

    /// Takes out those whose program is gone.
    fn clear(&self, queue: &mut Queue) {
        let gone: Vec<u64> = queue
            .tickets
            .iter()
            .filter(|ticket| !self.is_held(ticket.id) && !is_left_behind(ticket))
            .map(|ticket| ticket.id)
            .collect();
        for id in gone {
            queue.leave(id);
            let _ = std::fs::remove_file(self.lock_of(id));
        }
    }

    fn is_held(&self, id: u64) -> bool {
        let file = OpenOptions::new().write(true).open(self.lock_of(id));
        file.is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
    }

    fn lock_of(&self, id: u64) -> PathBuf {
        self.folder.join(format!("{id}.lock"))
    }
}

/// The program was ended by force, but the command it started goes on. It uses
/// the computer as before, so nobody else starts yet.
fn is_left_behind(ticket: &Ticket) -> bool {
    let (Some(started), Some(process)) = (ticket.started_at, &ticket.process) else {
        return false;
    };
    ticket.stop.is_none()
        && now() - started < LEFT_BEHIND
        && tree::identity(process.id).as_ref() == Some(process)
}

fn hold(path: &Path) -> Result<File> {
    let file = open(path)?;
    let begun = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::Error(error)) => return Err(error.into()),
            Err(TryLockError::WouldBlock) if begun.elapsed() > PATIENCE => {
                return Err(EngineError::new("queue_busy", path.display().to_string()));
            }
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

fn open(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    Ok(options.open(path)?)
}

fn private_folder(path: &Path) -> Result<()> {
    if path.is_dir() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    Ok(builder.create(path)?)
}

/// Seconds since 1970.
fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs() as i64)
}
