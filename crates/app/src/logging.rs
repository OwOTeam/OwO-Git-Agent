//! Logs twice: readable lines for people, JSON lines for searching.
//!
//! The files are in `logs/` in the data folder, one per day, seven at most.
//! They never contain keys, commit messages or source code.

use std::any::Any;
use std::path::{Path, PathBuf};

use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, fmt};

const KEPT_FILES: usize = 7;

pub fn folder(home: &Home) -> PathBuf {
    home.data.join("logs")
}

/// For short commands: only warnings, on standard error.
pub fn to_console() {
    let _ = fmt()
        .with_env_filter(filter("warn"))
        .with_writer(std::io::stderr)
        .try_init();
}

/// For the service. Keep the guard until the end: it writes the last lines.
pub fn to_console_and_file(folder: &Path) -> Result<WorkerGuard> {
    let files = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("owo-git-agent")
        .filename_suffix("jsonl")
        .max_log_files(KEPT_FILES)
        .build(folder)
        .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
    let (writer, guard) = tracing_appender::non_blocking(files);
    let console = fmt::layer().with_writer(std::io::stderr);
    let file = fmt::layer().json().flatten_event(true).with_writer(writer);
    let _ = tracing_subscriber::registry()
        .with(console.with_filter(filter("info")))
        .with(file.with_filter(filter("info")))
        .try_init();
    // A crash in a background task would otherwise only reach the console.
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(ToString::to_string);
        tracing::error!(place, reason = reason(info.payload()), "crash");
    }));
    Ok(guard)
}

/// Only words from the source code. Others can contain what was being read at
/// that moment, such as a conversation, and the place says enough without them.
fn reason(payload: &(dyn Any + Send)) -> &'static str {
    payload
        .downcast_ref::<&'static str>()
        .copied()
        .unwrap_or("left out")
}

fn filter(default: &str) -> EnvFilter {
    EnvFilter::try_from_env("OWO_GIT_AGENT_LOG").unwrap_or_else(|_| EnvFilter::new(default))
}

#[cfg(test)]
mod tests {
    use super::reason;

    #[test]
    fn a_crash_does_not_bring_what_was_read_into_the_log() {
        let words = String::from("cut in the middle of what somebody wrote");
        assert_eq!(reason(&words), "left out");
        assert_eq!(reason(&"no such place"), "no such place");
    }
}
