//! Puts the program where the system looks for programs, for this user only.
//! No administrator rights are needed on any system.

mod icon;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod macos;
#[cfg_attr(not(windows), allow(dead_code))]
mod windows;

use std::path::{Path, PathBuf};

use owo_git_engine::{EngineError, Result};

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(windows)]
use windows as system;

pub const NAME: &str = "OwO! Git Agent";

pub fn install() -> Result<()> {
    let program = std::env::current_exe()?;
    let installed = system::install(&program, &folders()?)?;
    println!("Installed: {}", installed.display());
    println!("You find it in the menu of your system as \"{NAME}\".");
    Ok(())
}

pub fn uninstall() -> Result<()> {
    system::uninstall(&folders()?)?;
    println!("Removed. Settings and the project list are still there.");
    Ok(())
}

/// Folders of the current user.
struct Folders {
    home: PathBuf,
    /// ~/.local/share, ~/Library/Application Support or %LOCALAPPDATA%.
    data: PathBuf,
}

fn folders() -> Result<Folders> {
    let base = directories::BaseDirs::new().ok_or_else(|| EngineError::code("no_home_folder"))?;
    Ok(Folders {
        home: base.home_dir().to_path_buf(),
        data: base.data_local_dir().to_path_buf(),
    })
}

/// Replaces a program that may be running. It cannot be overwritten then, but
/// it can be moved out of the way.
fn replace_program(from: &Path, to: &Path) -> Result<()> {
    let failed = |error: std::io::Error| {
        EngineError::new("install_failed", format!("{}: {error}", to.display()))
    };
    let same = from.canonicalize().ok() == to.canonicalize().ok();
    if same && to.exists() {
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let old = to.with_extension("old");
    remove_file(&old)?;
    if to.exists() {
        std::fs::rename(to, &old).map_err(failed)?;
    }
    if let Err(error) = std::fs::copy(from, to) {
        // Better the old version than none.
        let _ = std::fs::rename(&old, to);
        return Err(failed(error));
    }
    // On Windows the old file stays until the running program ends.
    let _ = std::fs::remove_file(&old);
    Ok(())
}

fn write(file: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, content)
        .map_err(|error| EngineError::new("install_failed", format!("{}: {error}", file.display())))
}

/// Removing something that is not there is fine.
fn remove_file(file: &Path) -> Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(EngineError::new(
            "install_failed",
            format!("{}: {error}", file.display()),
        )),
        _ => Ok(()),
    }
}
