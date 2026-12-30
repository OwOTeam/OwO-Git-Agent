//! Puts a new version in place of the installed one, and the old one back if
//! the new one does not run. See ADR-0022.
//!
//! This runs in a copy of the old program, after the service has ended. It
//! uses these commands of the new one, so they have to stay as they are:
//! `install --shell`, `serve --port` and `open --wait --in-tray`.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use clap::Args;
use owo_git_domain::opening::REGISTRATION_WARNING;
use owo_git_engine::hidden::hide;
use owo_git_engine::store::Home;
use owo_git_engine::update::clear;
use owo_git_engine::{EngineError, Result};

use crate::client::{self, Running};
use crate::install::{self, WINDOW};
#[cfg(not(unix))]
use crate::launch::detach;
use crate::{desktop, launch, logging, update};

/// Usually a fraction of a second. A program that ends is noticed at once.
const STARTS_WITHIN: Duration = Duration::from_secs(30);
/// The service itself waits up to 70 seconds for what is still running.
const ENDS_WITHIN: Duration = Duration::from_secs(90);
const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// Large, and nothing a new version would change the format of.
const NOT_SAVED: [&str; 5] = ["desktop", "logs", "updates", "wikis", "window"];

#[derive(Debug, Clone, Args)]
pub struct Order {
    /// Copy of the program that is installed now.
    #[arg(long)]
    pub previous: PathBuf,
    /// Folder with the new version.
    #[arg(long)]
    pub staged: PathBuf,
    /// What the new version says about itself.
    #[arg(long)]
    pub version: String,
    /// The user did not ask for it now, so no window comes to the front.
    #[arg(long)]
    pub quiet: bool,
}

/// The service has ended. Goes on in the copy of this program.
pub fn hand_over(port: u16, order: &Order) -> Result<()> {
    let mut command = Command::new(install::program_in(&order.previous)?);
    command
        .args(["replace", "--port", &port.to_string()])
        .args(["--version", &order.version])
        .arg("--previous")
        .arg(&order.previous)
        .arg("--staged")
        .arg(&order.staged);
    if order.quiet {
        command.arg("--quiet");
    }
    become_program(command)
}

/// On Unix, the process stays the same one: whoever started the service, for
/// example systemd, does not think that it has ended.
#[cfg(unix)]
fn become_program(mut command: Command) -> Result<()> {
    use std::os::unix::process::CommandExt;
    Err(command.exec().into())
}

#[cfg(not(unix))]
fn become_program(mut command: Command) -> Result<()> {
    detach(&mut command);
    command.spawn()?;
    Ok(())
}

pub async fn run(port: u16, order: &Order) -> Result<()> {
    let home = Home::locate()?;
    let log = logging::to_console_and_file(&logging::folder(&home))?;
    wait_until_gone(port).await?;
    let shell = install::installed_shell();
    let had_window = match &shell {
        Some(shell) => desktop::leave(shell, &home).await,
        None => false,
    };
    let shell = shell.is_some();
    let saved = update::folder(&home).join("saved");
    let mut trial = None;
    if let Err(error) = save(&home, &saved) {
        // Nothing has been changed yet. A copy that is not complete must never
        // come back over the settings, so the old version just starts again.
        report(&error, "no update without a copy of the settings");
    } else if let Err(error) = replace(port, order, &home, shell, &mut trial).await {
        report(&error, "back to the old version");
        if let Some(mut child) = trial.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        // Whatever comes back: without a service, the user has nothing at all.
        if let Err(error) = restore(&home, &saved) {
            report(&error, "the settings did not come back");
        }
        let window = order.previous.join(WINDOW);
        if let Err(error) = install::install(shell.then_some(window.as_path())) {
            report(&error, "the old version did not come back");
        }
    }
    let program = install::installed()?;
    if had_window {
        let quiet: &[&str] = if order.quiet { &["--in-tray"] } else { &[] };
        launch::reopen(&program, port, &[&["--wait"], quiet].concat())?;
    }
    if trial.is_some() {
        // It keeps running.
        return Ok(());
    }
    drop(log);
    let mut command = Command::new(program);
    command.args(["serve", "--port", &port.to_string()]);
    become_program(command)
}

fn report(error: &EngineError, what: &str) {
    tracing::error!(code = error.code, detail = error.detail, "{what}");
}

/// Installs the new version and sees whether it starts. On Windows, `trial` is
/// then the new service. On Unix it ends again, and this process becomes it.
async fn replace(
    port: u16,
    order: &Order,
    home: &Home,
    shell: bool,
    trial: &mut Option<Child>,
) -> Result<()> {
    let mut command = Command::new(install::program_in(&order.staged)?);
    // Nothing listens there any more. On the usual port, there could be another
    // service, which `install` would start again.
    command.args(["install", "--port", &port.to_string()]);
    if shell {
        command.arg("--shell").arg(order.staged.join(WINDOW));
    }
    let output = hide(&mut command).output()?;
    let said = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(EngineError::new("install_failed", said.into_owned()));
    }
    if said.lines().any(|line| line == REGISTRATION_WARNING) {
        tracing::warn!("{REGISTRATION_WARNING}");
    }
    let child = trial.insert(launch::start(&install::installed()?, port)?);
    let started = Instant::now();
    loop {
        if let Some(version) = client::version(port).await? {
            if version != order.version {
                return Err(EngineError::new("install_failed", version));
            }
            break;
        }
        if let Some(status) = child.try_wait()? {
            return Err(EngineError::new("start_failed", status.to_string()));
        }
        if started.elapsed() > STARTS_WITHIN {
            return Err(EngineError::code("start_failed"));
        }
        tokio::time::sleep(LOOK_AGAIN).await;
    }
    tracing::info!(version = order.version, "the new version runs");
    if cfg!(unix) {
        client::quit(port, home).await?;
        wait_until_gone(port).await?;
        child.wait()?;
        *trial = None;
    }
    Ok(())
}

pub async fn wait_until_gone(port: u16) -> Result<()> {
    let started = Instant::now();
    // One that is just ending can break off its answer, so an error is not the
    // end of waiting either.
    while !matches!(client::find(port).await, Ok(Running::No)) {
        if started.elapsed() > ENDS_WITHIN {
            return Err(EngineError::new("already_running", port.to_string()));
        }
        tokio::time::sleep(LOOK_AGAIN).await;
    }
    Ok(())
}

/// On macOS and in tests, both are the same folder.
fn places<'a>(home: &'a Home, saved: &Path) -> Vec<(&'a Path, PathBuf)> {
    let mut places = vec![(home.data.as_path(), saved.join("data"))];
    if home.config != home.data {
        places.push((home.config.as_path(), saved.join("config")));
    }
    places
}

fn save(home: &Home, saved: &Path) -> Result<()> {
    clear(saved)?;
    for (from, to) in places(home, saved) {
        copy_all(from, &to)?;
    }
    Ok(())
}

/// The old version cannot read settings that it does not know, so they come
/// back together with it.
fn restore(home: &Home, saved: &Path) -> Result<()> {
    for (to, from) in places(home, saved) {
        copy_all(&from, to)?;
    }
    Ok(())
}

/// Copies what is in the folder. Files that exist only in `to` stay.
fn copy_all(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let entries = match std::fs::read_dir(from) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        if NOT_SAVED.iter().any(|skipped| name == *skipped) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_all(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            copy_file(&entry.path(), &to.join(&name))?;
        }
    }
    Ok(())
}

/// Writes beside the old file first. If the disk is full, that one stays whole.
fn copy_file(from: &Path, to: &Path) -> Result<()> {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let copied = std::fs::copy(from, &part).and_then(|_| std::fs::rename(&part, to));
    if copied.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    Ok(copied?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_they_were() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home {
            config: folder.path().join("config"),
            data: folder.path().join("data"),
            isolated: true,
        };
        let write = |path: &Path, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let settings = home.config.join("settings.json");
        let board = home.data.join("boards/one.json");
        let window = home.data.join("desktop/cache");
        for file in [&settings, &board, &window] {
            write(file, "old");
        }
        let saved = home.data.join("updates/saved");
        save(&home, &saved).unwrap();
        for file in [&settings, &board, &window] {
            write(file, "new");
        }
        restore(&home, &saved).unwrap();
        let read = |path: &Path| std::fs::read_to_string(path).unwrap();
        assert_eq!(
            (read(&settings), read(&board)),
            ("old".into(), "old".into())
        );
        // The window keeps its own things.
        assert_eq!(read(&window), "new");
        assert!(!saved.join("data/desktop").exists() && !saved.join("data/updates").exists());
        assert!(!settings.with_file_name("settings.json.part").exists());
    }

    #[test]
    fn a_copy_that_fails_leaves_the_old_file_whole() {
        let folder = tempfile::tempdir().unwrap();
        let (from, to) = (folder.path().join("from"), folder.path().join("to"));
        std::fs::write(&to, "old").unwrap();
        // Something is in the way of the file that is written first.
        std::fs::create_dir(folder.path().join("to.part")).unwrap();
        std::fs::write(&from, "new").unwrap();
        assert!(copy_file(&from, &to).is_err());
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "old");
    }
}
