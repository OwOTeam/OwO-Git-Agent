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
use owo_git_engine::store::Home;
use owo_git_engine::update::clear;
use owo_git_engine::{EngineError, Result};

use crate::client::{self, Running};
use crate::install::{self, WINDOW};
use crate::launch::{detach, start};
use crate::{desktop, logging, update};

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
    if let Err(error) = replace(port, order, &home, &saved, shell, &mut trial).await {
        tracing::error!(
            code = error.code,
            detail = error.detail,
            "back to the old version"
        );
        if let Some(mut child) = trial.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        go_back(order, &home, &saved, shell)?;
    }
    let program = install::installed()?;
    if had_window {
        let mut command = Command::new(&program);
        command.args(["open", "--wait", "--port", &port.to_string()]);
        if order.quiet {
            command.arg("--in-tray");
        }
        detach(&mut command);
        command.spawn()?;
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

/// Installs the new version and sees whether it starts. On Windows, `trial` is
/// then the new service. On Unix it ends again, and this process becomes it.
async fn replace(
    port: u16,
    order: &Order,
    home: &Home,
    saved: &Path,
    shell: bool,
    trial: &mut Option<Child>,
) -> Result<()> {
    save(home, saved)?;
    let mut command = Command::new(install::program_in(&order.staged)?);
    command.arg("install");
    if shell {
        command.arg("--shell").arg(order.staged.join(WINDOW));
    }
    let output = command.output()?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stderr).into_owned();
        return Err(EngineError::new("install_failed", text));
    }
    let child = trial.insert(start(&install::installed()?, port)?);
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

/// The old version cannot read settings that it does not know, so they come
/// back together with it.
fn go_back(order: &Order, home: &Home, saved: &Path, shell: bool) -> Result<()> {
    restore(home, saved)?;
    let window = order.previous.join(WINDOW);
    install::install(shell.then_some(window.as_path()))
}

async fn wait_until_gone(port: u16) -> Result<()> {
    let started = Instant::now();
    while matches!(client::find(port).await?, Running::Yes) {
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
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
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
    }
}
