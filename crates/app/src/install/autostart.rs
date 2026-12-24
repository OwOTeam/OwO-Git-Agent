//! Starts the program when the user signs in to the computer. The entry of the
//! system is the only place that says whether this is on, because it can also
//! be changed there.

use std::path::{Path, PathBuf};

use owo_git_engine::{EngineError, Result};
use tokio::task::spawn_blocking;

use super::{folders, is_installed, system};

/// Next to the clock, without a window.
pub const COMMAND: [&str; 2] = ["open", "--in-tray"];

/// A build in some folder may be gone tomorrow.
pub fn is_available() -> bool {
    is_installed()
}

pub async fn is_on() -> Result<bool> {
    aside(|| system::starts(&place()?)).await
}

pub async fn set(on: bool) -> Result<()> {
    if on && !is_available() {
        return Err(EngineError::code("update_not_possible"));
    }
    aside(move || {
        let program = system::program(&folders()?);
        system::set_start(&place()?, on.then_some(&program))
    })
    .await?;
    tracing::info!(on, "start with the system");
    Ok(())
}

pub fn remove() -> Result<()> {
    system::set_start(&place()?, None)
}

fn place() -> Result<PathBuf> {
    let base = directories::BaseDirs::new();
    let base = base.ok_or_else(|| EngineError::code("no_home_folder"))?;
    Ok(system::start_entry(base.home_dir(), base.config_dir()))
}

/// Windows is asked through another program, which takes a moment.
async fn aside<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    spawn_blocking(work)
        .await
        .map_err(|error| EngineError::new("io_failed", error.to_string()))?
}

/// For systems on which a file is enough: it is there or not.
#[cfg_attr(windows, allow(dead_code))]
pub(super) fn write_or_remove(entry: &Path, content: Option<String>) -> Result<()> {
    match content {
        Some(content) => super::write(entry, content),
        None => super::remove_file(entry),
    }
}
