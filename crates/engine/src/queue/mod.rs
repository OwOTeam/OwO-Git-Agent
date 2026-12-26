//! The line in which heavy work waits, shared by all programs of the user.
//!
//! It is a file in the data folder, so it works without the service. Every
//! waiting program holds a lock on a file of its own. However it ends, the
//! system lets go of the lock, and the next one who looks clears the place.
//! For Go readers: `File::lock` is `syscall.Flock`, and a `File` that goes out
//! of scope is closed, as with `defer file.Close()`.

mod awake;
mod builds;
mod caches;
mod place;
mod program;
mod room;
mod run;
mod signals;
mod state;
#[cfg(all(test, unix))]
mod tests;
mod tools;
mod view;
mod wait;
mod watch;

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use owo_git_domain::queue::{Queue, Run, Ticket, Turn, outlook, places};

pub use owo_git_domain::queue::{Bytes, End, HOLDS, LONG_WAIT, Outlook};
pub use place::Request;
pub use program::program;
pub use run::{Ending, INSIDE, Notice, Reuse, Wishes};
pub use signals::Caller;
pub use view::{Entry, State, View};

use awake::Awake;

use crate::error::{EngineError, Result};
use crate::journal::Journal;
use crate::keyed::new_key;
use crate::store::{Home, read_json, write_json, write_private};
use crate::tree;
use crate::true_path::true_path;

/// How often a program that waits or watches looks at the line.
const LOOK: Duration = Duration::from_millis(500);
/// Nobody holds the line for longer than it takes to write a small file.
const PATIENCE: Duration = Duration::from_secs(10);
/// A command whose program is gone keeps its place for so long at most.
const LEFT_BEHIND: i64 = 60 * 60;
const KEPT_DAYS: i64 = 90;
const DAY: i64 = 24 * 60 * 60;

pub struct Line {
    folder: PathBuf,
    patience: Patience,
}

/// How long to wait for what. Shorter in tests.
#[derive(Debug, Clone, Copy)]
struct Patience {
    /// After so long, the others no longer wait for a command.
    holds: Duration,
    /// Looking for space can mean to look at very many files.
    look_for_space: Duration,
    /// Others that run may make room when they end.
    space: Duration,
    /// Nobody else runs, so nothing in the line will make room.
    space_alone: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Patience {
            holds: Duration::from_secs(HOLDS.unsigned_abs()),
            look_for_space: Duration::from_secs(20),
            space: Duration::from_secs(30 * 60),
            space_alone: Duration::from_secs(2 * 60),
        }
    }
}

/// A place in the line. The system gives it back when this program ends.
struct Held {
    id: u64,
    _lock: File,
}

/// What a program that waits finds in the line.
struct Seen {
    turn: Turn,
    /// `None` once it runs.
    outlook: Option<Outlook>,
    /// So many others do the same.
    twins: usize,
    /// The others that run and that everybody waits for.
    holding: Vec<u64>,
}

impl Line {
    pub fn of(home: &Home) -> Self {
        Line {
            folder: home.data.join("queue"),
            patience: Patience::default(),
        }
    }

    /// Everybody in the line, and what to expect.
    pub fn look(&self) -> Result<(Queue, Vec<Outlook>)> {
        self.change(|queue| {
            let outlook = outlook(queue, now(), at_once(queue));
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

    /// Before all others that wait.
    pub fn jump(&self, id: u64) -> Result<()> {
        self.change(|queue| match queue.jump(id, now()) {
            true => Ok(()),
            false => Err(EngineError::new("queue_gone", id.to_string())),
        })
    }

    /// What a command of this line has in its environment.
    fn mark(&self, id: u64) -> String {
        let folder = true_path(&self.folder);
        let folder = folder.unwrap_or_else(|_| self.folder.clone());
        format!("{id}:{}", folder.display())
    }

    /// Whether this program was started by a command that has its turn here.
    fn is_inside(&self) -> bool {
        let mark = std::env::var_os(INSIDE).unwrap_or_default();
        let mark = mark.to_string_lossy();
        let id = mark.split(':').next().and_then(|id| id.parse().ok());
        id.is_some_and(|id| mark == self.mark(id) && self.runs(id))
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

    /// `waited`: how long the program that asks has waited.
    fn visit(&self, held: &Held, waited: &mut Awake) -> Result<Seen> {
        self.change(|queue| {
            match queue.paused {
                true => waited.skip(Instant::now()),
                false => {
                    let waited = waited.at(Instant::now()).as_secs() as i64;
                    queue.count(held.id, waited, now());
                }
            }
            let places = at_once(queue);
            let turn = queue.visit(held.id, now(), places);
            let mut all = outlook(queue, now(), places).into_iter();
            Ok(Seen {
                turn,
                outlook: all.find(|outlook| outlook.id == held.id),
                twins: queue.twins(held.id),
                holding: others_holding(queue, held.id),
            })
        })
    }

    /// The others no longer wait for it. If this cannot be written, it is tried
    /// again.
    fn give_way(&self, id: u64) {
        let _ = self.change(|queue| {
            queue.give_way(id);
            Ok(())
        });
    }

    /// The next one may start. What is remembered of the run helps to say how
    /// long the same command takes.
    fn leave(&self, held: Option<Held>, run: Option<&Run>) -> Result<()> {
        if held.is_none() && run.is_none() {
            return Ok(());
        }
        self.change(|queue| {
            if let Some(held) = &held {
                queue.leave(held.id);
                let _ = std::fs::remove_file(self.lock_of(held.id));
            }
            let Some(run) = run else { return Ok(()) };
            let runs = self.runs_of_all();
            runs.forget_before(run.at - KEPT_DAYS * DAY);
            runs.add(run.at, run)
        })
    }

    /// Of the same command, oldest first.
    fn runs_of(&self, digest: &str) -> Vec<Run> {
        let (from, to) = (now() - KEPT_DAYS * DAY, now() + DAY);
        let runs = self.runs_of_all().between(from, to, |run: &Run| run.at);
        let mut runs = runs.unwrap_or_default();
        runs.retain(|run| run.digest == digest);
        // They were written down in the order in which they ended.
        runs.sort_by_key(|run| run.at + run.waited + run.took);
        runs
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

fn others_holding(queue: &Queue, own: u64) -> Vec<u64> {
    let holding = queue
        .tickets
        .iter()
        .filter(|one| one.holds() && one.id != own);
    holding.map(|one| one.id).collect()
}

/// The program was ended by force, but the command it started goes on. It uses
/// the computer as before, so nobody else starts yet.
fn is_left_behind(ticket: &Ticket) -> bool {
    let (Some(started), Some(process)) = (ticket.started_at, &ticket.process) else {
        return false;
    };
    !ticket.cancelled
        && now() - started < LEFT_BEHIND
        && tree::identity(process.id).as_ref() == Some(process)
}

fn at_once(queue: &Queue) -> usize {
    let wanted = queue.at_once.max(1);
    let running = queue.holding();
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let memory = if wanted > 1 { free_memory() } else { None };
    places(wanted, running, cores, memory)
}

/// Bytes that programs can still get. Only Linux says so in a file.
fn free_memory() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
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
