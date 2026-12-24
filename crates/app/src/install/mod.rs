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

use crate::desktop;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(windows)]
use windows as system;

pub const NAME: &str = "OwO! Git Agent";

pub fn install(shell: Option<&Path>) -> Result<()> {
    let program = std::env::current_exe()?;
    let folders = folders()?;
    let installed = system::install(&program, &folders)?;
    println!("Installed: {}", installed.display());
    if let Some(shell) = shell {
        let program = system::program(&folders);
        install_shell(shell, &program)?;
        if let Some(hint) = desktop::hint(&program) {
            println!("\n{hint}");
        }
    }
    println!("You find it in the menu of your system as \"{NAME}\".");
    Ok(())
}

pub fn uninstall() -> Result<()> {
    let folders = folders()?;
    remove_folder(&shell_folder(&system::program(&folders)))?;
    system::uninstall(&folders)?;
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

/// Puts the desktop window next to the installed program.
fn install_shell(from: &Path, program: &Path) -> Result<()> {
    if !desktop::program_in(from).is_file() {
        let place = from.display().to_string();
        return Err(EngineError::new(
            "install_failed",
            format!("{place}: no window"),
        ));
    }
    let to = shell_folder(program);
    let failed = |error: std::io::Error| {
        EngineError::new("install_failed", format!("{}: {error}", to.display()))
    };
    // Complete before it takes the place of the old one, which may be running.
    let (new, old) = (to.with_extension("new"), to.with_extension("old"));
    remove_folder(&new)?;
    remove_folder(&old)?;
    copy_folder(from, &new).map_err(failed)?;
    if cfg!(target_os = "linux") {
        write(
            &new.join(desktop::RULE),
            desktop::rule(&desktop::program_in(&to)),
        )?;
    }
    if to.exists() {
        std::fs::rename(&to, &old).map_err(failed)?;
    }
    std::fs::rename(&new, &to).map_err(failed)?;
    // On Windows, files of a window that is still open stay until the next time.
    let _ = std::fs::remove_dir_all(&old);
    println!("Desktop window: {}", to.display());
    Ok(())
}

/// Without `..`, because the path ends up in a rule of the system.
fn shell_folder(program: &Path) -> PathBuf {
    let mut folder = program.parent().unwrap_or(program).to_path_buf();
    for part in Path::new(desktop::FOLDER) {
        if part == ".." {
            folder.pop();
        } else {
            folder.push(part);
        }
    }
    folder
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_folder(&source, &target)?;
        } else if kind.is_symlink() {
            // Frameworks on macOS consist of links to their current version.
            link(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(std::fs::read_link(from)?, to)
}

#[cfg(not(unix))]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to).map(|_| ())
}

fn remove_folder(folder: &Path) -> Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(EngineError::new(
            "install_failed",
            format!("{}: {error}", folder.display()),
        )),
        _ => Ok(()),
    }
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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_replaced_as_a_whole() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("bin/owo-git-agent");
        let built = folder.path().join("built");
        std::fs::create_dir_all(built.join("locales")).unwrap();
        assert_eq!(
            install_shell(&built, &program).unwrap_err().code,
            "install_failed"
        );
        std::fs::write(built.join("owo-git-agent-window"), "one").unwrap();
        std::fs::write(built.join("locales/en.pak"), "words").unwrap();
        install_shell(&built, &program).unwrap();
        let place = folder.path().join("lib/owo-git-agent");
        assert_eq!(shell_folder(&program), place);
        std::fs::remove_file(built.join("locales/en.pak")).unwrap();
        std::fs::write(built.join("owo-git-agent-window"), "two").unwrap();
        install_shell(&built, &program).unwrap();
        let text = std::fs::read_to_string(place.join("owo-git-agent-window")).unwrap();
        assert_eq!(text, "two");
        assert!(!place.join("locales/en.pak").exists());
        let rule = std::fs::read_to_string(place.join(desktop::RULE)).unwrap();
        assert!(rule.contains(&format!("\"{}/owo-git-agent-window\"", place.display())));
        let left = std::fs::read_dir(folder.path().join("lib"))
            .unwrap()
            .count();
        assert_eq!(left, 1);
    }
}
