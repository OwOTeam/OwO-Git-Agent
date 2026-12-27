//! A shell in the folder of a project.
//!
//! The shell belongs to the service and not to the window: closing or
//! reloading the window does not stop what runs in it. For Go readers: this is
//! what `creack/pty` does, with one thread that copies the output.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::watch;

use crate::error::{EngineError, Result};
use crate::tree::{Ending, Signal};

mod shells;
pub(crate) use shells::Catalog;
pub use shells::{ShellChoice, ShellChoices, ShellId};

/// Output that is kept for a window that comes back.
const KEPT_BYTES: usize = 512 * 1024;

pub struct Terminal {
    input: Mutex<Box<dyn Write + Send>>,
    screen: Mutex<Box<dyn MasterPty + Send>>,
    shell: Arc<Mutex<Option<Box<dyn Child + Send + Sync>>>>,
    output: Arc<Output>,
}

struct Output {
    kept: Mutex<Kept>,
    /// Announces new output, and its end.
    news: watch::Sender<()>,
}

#[derive(Default)]
struct Kept {
    bytes: VecDeque<u8>,
    /// Bytes that were written before the first one that is kept.
    dropped: u64,
    ended: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(error: impl std::fmt::Display) -> EngineError {
    EngineError::new("terminal_failed", error.to_string())
}

fn size(columns: u16, rows: u16) -> PtySize {
    PtySize {
        cols: columns.clamp(2, 1000),
        rows: rows.clamp(2, 1000),
        pixel_width: 0,
        pixel_height: 0,
    }
}

impl Terminal {
    fn spawn(folder: &Path, columns: u16, rows: u16, mut command: CommandBuilder) -> Result<Self> {
        let pair = native_pty_system()
            .openpty(size(columns, rows))
            .map_err(failed)?;
        command.cwd(folder);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        // The service may itself have been started from a Git hook.
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
            command.env_remove(name);
        }
        let mut source = pair.master.try_clone_reader().map_err(failed)?;
        let input = pair.master.take_writer().map_err(failed)?;
        let shell = Arc::new(Mutex::new(Some(
            pair.slave.spawn_command(command).map_err(failed)?,
        )));
        // The end of the output is only seen when nobody else holds this side.
        drop(pair.slave);
        let output = Arc::new(Output {
            kept: Mutex::default(),
            news: watch::Sender::new(()),
        });
        let terminal = Terminal {
            input: Mutex::new(input),
            screen: Mutex::new(pair.master),
            shell: Arc::clone(&shell),
            output: Arc::clone(&output),
        };
        std::thread::spawn(move || {
            let mut part = [0; 8192];
            while let Ok(count) = source.read(&mut part) {
                if count == 0 {
                    break;
                }
                output.add(&part[..count]);
            }
            // Hold the lock only while polling. Ending needs the process
            // number before it can be reaped and reused.
            loop {
                {
                    let mut shell = lock(&shell);
                    if !shell
                        .as_mut()
                        .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
                    {
                        *shell = None;
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            lock(&output.kept).ended = true;
            output.news.send_replace(());
        });
        Ok(terminal)
    }

    pub fn write(&self, text: &str) -> Result<()> {
        let mut input = lock(&self.input);
        input.write_all(text.as_bytes()).map_err(failed)?;
        input.flush().map_err(failed)
    }

    pub fn resize(&self, columns: u16, rows: u16) -> Result<()> {
        let screen = lock(&self.screen);
        screen.resize(size(columns, rows)).map_err(failed)
    }

    /// Ends the shell, and tells everyone who reads. A program that was left
    /// in the background may hold the terminal open, so this does not wait.
    pub fn end(&self) {
        let mut shell = lock(&self.shell);
        if !lock(&self.output.kept).ended {
            if let Some(child) = shell.as_mut() {
                if let Some(id) = child.process_id() {
                    Ending::ask(id, None, Signal::Kill);
                }
                let _ = child.kill();
            }
        }
        lock(&self.output.kept).ended = true;
        self.output.news.send_replace(());
    }

    pub fn is_running(&self) -> bool {
        !lock(&self.output.kept).ended
    }

    /// Output after the first `from` bytes, as soon as there is some, and where
    /// it ends. `None` means that the shell has ended and all was read.
    pub async fn read(&self, from: u64) -> Option<(Vec<u8>, u64)> {
        let mut news = self.output.news.subscribe();
        loop {
            {
                let kept = lock(&self.output.kept);
                let end = kept.dropped + kept.bytes.len() as u64;
                if end > from {
                    let skip = from.saturating_sub(kept.dropped) as usize;
                    return Some((kept.bytes.iter().skip(skip).copied().collect(), end));
                }
                if kept.ended {
                    return None;
                }
            }
            news.changed().await.ok()?;
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.end();
    }
}

impl Output {
    fn add(&self, part: &[u8]) {
        {
            let mut kept = lock(&self.kept);
            kept.bytes.extend(part);
            let extra = kept.bytes.len().saturating_sub(KEPT_BYTES);
            kept.bytes.drain(..extra);
            kept.dropped += extra as u64;
        }
        self.news.send_replace(());
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    async fn wait_for(terminal: &Terminal, text: &str) -> u64 {
        let mut seen = String::new();
        let mut at = 0;
        while let Some((bytes, end)) = terminal.read(at).await {
            seen.push_str(&String::from_utf8_lossy(&bytes));
            at = end;
            if seen.contains(text) {
                return at;
            }
        }
        panic!("{text} is missing in {seen}")
    }

    #[tokio::test]
    async fn runs_in_the_folder_and_keeps_its_output() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("here.txt"), "").unwrap();
        let terminal =
            Terminal::spawn(folder.path(), 80, 24, CommandBuilder::new("/bin/sh")).unwrap();
        terminal.write("ls; echo sum$((20+3))\n").unwrap();
        wait_for(&terminal, "here.txt").await;
        // A window that comes back reads from the start.
        wait_for(&terminal, "sum23").await;
        terminal.resize(100, 30).unwrap();
        assert!(terminal.is_running());
        terminal.write("exit\n").unwrap();
        let mut at = 0;
        while let Some((_, end)) = terminal.read(at).await {
            at = end;
        }
        assert!(!terminal.is_running());
    }
}
