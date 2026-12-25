//! `%LOCALAPPDATA%\Programs` and a shortcut in the Start menu.

use std::path::{Path, PathBuf};
use std::process::Command;

use owo_git_engine::hidden::hide;
use owo_git_engine::{EngineError, Result};

use super::autostart::COMMAND;
use super::{Folders, NAME, icon, remove_file, replace_program, write};

/// Windows offers shortcuts only through COM, and PowerShell reaches it
/// without another library. The paths arrive as variables: as part of the
/// text, a quotation mark in a folder name would become code.
const MAKE_SHORTCUT: &str = "$menu = [Environment]::GetFolderPath($env:OWO_FOLDER); \
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $menu ($env:OWO_NAME + '.lnk'))); \
    $link.TargetPath = $env:OWO_PROGRAM; $link.Arguments = $env:OWO_ARGUMENTS; \
    $link.IconLocation = $env:OWO_ICON; $link.WindowStyle = 7; $link.Save()";

const REMOVE_SHORTCUT: &str = "$menu = [Environment]::GetFolderPath($env:OWO_FOLDER); \
    $link = Join-Path $menu ($env:OWO_NAME + '.lnk'); \
    if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link }";

/// The task manager can turn a shortcut in the folder for the start off. It
/// remembers that here, and an odd first number means off.
const FORGET_CHOICE: &str = "$name = $env:OWO_NAME + '.lnk'; \
    $key = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder'; \
    $known = Get-ItemProperty -ErrorAction SilentlyContinue -Path $key; \
    if ($known -and ($known.PSObject.Properties.Name -contains $name)) { Remove-ItemProperty -Path $key -Name $name }";
const STARTS: &str = "$name = $env:OWO_NAME + '.lnk'; \
    $there = Test-Path (Join-Path ([Environment]::GetFolderPath($env:OWO_FOLDER)) $name); \
    $choice = (Get-ItemProperty -ErrorAction SilentlyContinue \
    'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder').$name; \
    if ($there -and -not ($choice -and ($choice[0] % 2))) { 'on' } else { 'off' }";

/// Names of folders, as PowerShell knows them.
const MENU: &str = "Programs";
const START: &str = "Startup";

pub fn program(folders: &Folders) -> PathBuf {
    let folder = folders.data.join("Programs").join(NAME);
    folder.join("owo-git-agent.exe")
}

pub fn install(from: &Path, folders: &Folders) -> Result<PathBuf> {
    let program = program(folders);
    let picture = picture(&program);
    replace_program(from, &program)?;
    write(&picture, icon::ico(icon::PNG_256))?;
    powershell(MAKE_SHORTCUT, MENU, &program, "open")?;
    Ok(program)
}

pub fn uninstall(folders: &Folders) -> Result<()> {
    let program = program(folders);
    powershell(REMOVE_SHORTCUT, MENU, &program, "")?;
    remove_file(&program)?;
    remove_file(&picture(&program))
}

fn picture(program: &Path) -> PathBuf {
    program.with_file_name("icon.ico")
}

/// Not used: the folder is asked for by its name, because it can be moved.
pub fn start_entry(_home: &Path, _config: &Path) -> PathBuf {
    PathBuf::new()
}

pub fn starts(_entry: &Path) -> Result<bool> {
    Ok(powershell(STARTS, START, Path::new(""), "")?.trim() == "on")
}

/// A shortcut and not an entry in the registry: only a shortcut can start a
/// program of the console without showing its window.
pub fn set_start(_entry: &Path, program: Option<&PathBuf>) -> Result<()> {
    let nothing = PathBuf::new();
    let program = match program {
        Some(program) => {
            powershell(MAKE_SHORTCUT, START, program, &COMMAND.join(" "))?;
            program
        }
        None => {
            powershell(REMOVE_SHORTCUT, START, &nothing, "")?;
            &nothing
        }
    };
    powershell(FORGET_CHOICE, START, program, "").map(|_| ())
}

/// Without `exit 0`, PowerShell also ends with an error if the last command only
/// found nothing to do. Real errors end it before.
fn powershell(script: &str, folder: &str, program: &Path, arguments: &str) -> Result<String> {
    let script = format!("$ErrorActionPreference = 'Stop'; {script}; exit 0");
    let output = hide(&mut Command::new("powershell"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("OWO_NAME", NAME)
        .env("OWO_FOLDER", folder)
        .env("OWO_PROGRAM", program)
        .env("OWO_ARGUMENTS", arguments)
        .env("OWO_ICON", picture(program))
        .output()?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    Err(EngineError::new("install_failed", text))
}
