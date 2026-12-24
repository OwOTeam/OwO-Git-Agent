//! `%LOCALAPPDATA%\Programs` and a shortcut in the Start menu.

use std::path::{Path, PathBuf};
use std::process::Command;

use owo_git_engine::{EngineError, Result};

use super::{Folders, NAME, icon, remove_file, replace_program, write};

/// Windows offers shortcuts only through COM, and PowerShell reaches it
/// without another library. The paths arrive as variables: as part of the
/// text, a quotation mark in a folder name would become code.
const MAKE_SHORTCUT: &str = "$ErrorActionPreference = 'Stop'; \
    $menu = [Environment]::GetFolderPath('Programs'); \
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $menu ($env:OWO_NAME + '.lnk'))); \
    $link.TargetPath = $env:OWO_PROGRAM; $link.Arguments = 'open'; \
    $link.IconLocation = $env:OWO_ICON; $link.WindowStyle = 7; $link.Save()";

const REMOVE_SHORTCUT: &str = "$menu = [Environment]::GetFolderPath('Programs'); \
    Remove-Item -ErrorAction SilentlyContinue (Join-Path $menu ($env:OWO_NAME + '.lnk'))";

pub fn program(folders: &Folders) -> PathBuf {
    let folder = folders.data.join("Programs").join(NAME);
    folder.join("owo-git-agent.exe")
}

pub fn install(from: &Path, folders: &Folders) -> Result<PathBuf> {
    let program = program(folders);
    let picture = program.with_file_name("icon.ico");
    replace_program(from, &program)?;
    write(&picture, icon::ico(icon::PNG_256))?;
    powershell(MAKE_SHORTCUT, &program, &picture)?;
    Ok(program)
}

pub fn uninstall(folders: &Folders) -> Result<()> {
    let program = program(folders);
    let picture = program.with_file_name("icon.ico");
    powershell(REMOVE_SHORTCUT, &program, &picture)?;
    remove_file(&program)?;
    remove_file(&picture)
}

fn powershell(script: &str, program: &Path, icon: &Path) -> Result<()> {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("OWO_NAME", NAME)
        .env("OWO_PROGRAM", program)
        .env("OWO_ICON", icon)
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    Err(EngineError::new("install_failed", text))
}
