//! `%LOCALAPPDATA%\Programs` and a shortcut in the Start menu.

use std::path::{Path, PathBuf};
use std::process::Command;

use owo_git_engine::hidden::hide;
use owo_git_engine::{EngineError, Result};

use super::autostart::COMMAND;
use super::{
    Folders, NAME, SHOWN, failed_at, gone, icon, patiently, remove_file, replace_program, write,
};

/// Windows offers shortcuts only through COM, and PowerShell reaches it
/// without another library. The paths arrive as variables: as part of the
/// text, a quotation mark in a folder name would become code.
/// One of a build before the first release has the name without the edition.
const MAKE_SHORTCUT: &str = "$menu = [Environment]::GetFolderPath($env:OWO_FOLDER); \
    $old = Join-Path $menu ($env:OWO_OLD_NAME + '.lnk'); \
    if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old }; \
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $menu ($env:OWO_NAME + '.lnk'))); \
    $link.TargetPath = $env:OWO_PROGRAM; $link.Arguments = $env:OWO_ARGUMENTS; \
    $link.IconLocation = $env:OWO_ICON; $link.WindowStyle = [int]$env:OWO_STYLE; $link.Save()";

const REMOVE_SHORTCUT: &str = "$menu = [Environment]::GetFolderPath($env:OWO_FOLDER); \
    foreach ($name in $env:OWO_NAME, $env:OWO_OLD_NAME) { $link = Join-Path $menu ($name + '.lnk'); \
    if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link } }";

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

/// The same for a shortcut that is about to get its new name.
const KEEP_CHOICE: &str = "$old = $env:OWO_OLD_NAME + '.lnk'; \
    $key = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder'; \
    $known = Get-ItemProperty -ErrorAction SilentlyContinue -Path $key; \
    if ($known -and ($known.PSObject.Properties.Name -contains $old)) { \
    New-ItemProperty -Force -Path $key -Name ($env:OWO_NAME + '.lnk') -PropertyType Binary -Value ([byte[]]$known.$old) | Out-Null; \
    Remove-ItemProperty -Path $key -Name $old }";

const HAS_SHORTCUT: &str = "$menu = [Environment]::GetFolderPath($env:OWO_FOLDER); \
    (Test-Path -LiteralPath (Join-Path $menu ($env:OWO_NAME + '.lnk'))) -or (Test-Path -LiteralPath (Join-Path $menu ($env:OWO_OLD_NAME + '.lnk')))";

/// Names of folders, as PowerShell knows them.
const MENU: &str = "Programs";
const START: &str = "Startup";

/// Starts the program without its console (`src/bin/owo-git-agent-start.rs`).
const STARTER: &str = "owo-git-agent-start.exe";
/// Other programs that lie next to this one.
pub const BESIDE: [&str; 1] = [STARTER];

pub fn program(folders: &Folders) -> PathBuf {
    let folder = folders.data.join("Programs").join(NAME);
    folder.join("owo-git-agent.exe")
}

pub fn install(from: &Path, folders: &Folders) -> Result<PathBuf> {
    let program = program(folders);
    let picture = picture(&program);
    replace_program(from, &program)?;
    let starter = from.with_file_name(STARTER);
    if starter.is_file() {
        replace_program(&starter, &program.with_file_name(STARTER))?;
    }
    write(&picture, icon::ico(icon::PNG_256))?;
    powershell(MAKE_SHORTCUT, MENU, &program, "open")?;
    // One from an older version leads past the starter. Whether the task
    // manager has turned it off stays as it is.
    if powershell(HAS_SHORTCUT, START, &program, "")?.trim() == "True" {
        powershell(KEEP_CHOICE, START, &program, "")?;
        powershell(MAKE_SHORTCUT, START, &program, &COMMAND.join(" "))?;
    }
    Ok(program)
}

pub fn uninstall(folders: &Folders) -> Result<()> {
    let program = program(folders);
    powershell(REMOVE_SHORTCUT, MENU, &program, "")?;
    if super::is_installed() {
        // This very program. Windows does not delete one that runs, but lets it
        // be moved on the same disk. In its folder for such things, it cleans up
        // by itself some day.
        let name = format!("owo-git-agent-{}.old", std::process::id());
        let away = folders.data.join("Temp").join(name);
        std::fs::rename(&program, &away).map_err(failed_at(&program))?;
        println!("Windows deletes the rest later: {}", away.display());
    } else {
        patiently(|| gone(std::fs::remove_file(&program))).map_err(failed_at(&program))?;
    }
    remove_file(&program.with_file_name(STARTER))?;
    remove_file(&picture(&program))?;
    // Only if nothing of somebody else is in it. A terminal that is in this
    // folder keeps it, and then it stays empty.
    if let Some(folder) = program.parent() {
        let _ = std::fs::remove_dir(folder);
    }
    Ok(())
}

/// What a shortcut starts, and how. The program itself is one of the console,
/// so Windows opens a window for it; `7` at least minimizes that. It is only
/// for an installation without the starter.
fn target(program: &Path) -> (PathBuf, &'static str) {
    let starter = program.with_file_name(STARTER);
    if starter.is_file() {
        (starter, "1")
    } else {
        (program.to_path_buf(), "7")
    }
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
    let (target, style) = target(program);
    let output = hide(&mut Command::new("powershell"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("OWO_NAME", SHOWN)
        .env("OWO_OLD_NAME", NAME)
        .env("OWO_FOLDER", folder)
        .env("OWO_PROGRAM", target)
        .env("OWO_STYLE", style)
        .env("OWO_ARGUMENTS", arguments)
        .env("OWO_ICON", picture(program))
        .output()?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    Err(EngineError::new("install_failed", text))
}
