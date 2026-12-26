//! Starts the program that lies next to it, without the window of a console.
//!
//! `owo-git-agent.exe` is used in a terminal, so it is a program of the console,
//! and Windows opens a window for such a program when a shortcut starts it. This
//! one is not, so the shortcuts lead here. Only Windows has this problem; on
//! other systems this is built, but not installed.
//!
//! Nobody sees what the program prints then, so this one shows why it failed.
//!
//! The hook of an agent leads here as well (ADR-0060). Then this one does all of
//! it alone: at each step, a second program would cost time for nothing.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::ffi::OsString;
use std::fs::File;
use std::process::{Command, ExitCode};

use owo_git_engine::follow::answer_hook;
use owo_git_engine::hidden::hide;

const TITLE: &str = "OwO! Git Agent (Community)";
/// A sign for a warning, and in front of all other windows. This is a message
/// box of the system, reached without another library.
const SHOW: &str = "[void](New-Object -ComObject WScript.Shell).Popup($env:OWO_TEXT, 0, $env:OWO_TITLE, 48 + 4096)";

/// Waits for the other one, so that the pointer shows that something happens.
fn main() -> ExitCode {
    let options: Vec<OsString> = std::env::args_os().skip(1).collect();
    if answer_hook(&options) {
        return ExitCode::SUCCESS;
    }
    let Err(why) = start(&options) else {
        return ExitCode::SUCCESS;
    };
    // Nobody asked for it when the system starts it. It is in the log.
    if !options.iter().any(|option| option == "--in-tray") {
        let _ = hide(&mut Command::new("powershell"))
            .args(["-NoProfile", "-NonInteractive", "-Command", SHOW])
            .env("OWO_TITLE", TITLE)
            .env("OWO_TEXT", why)
            .status();
    }
    ExitCode::FAILURE
}

fn start(options: &[OsString]) -> Result<(), String> {
    let own = std::env::current_exe().map_err(|error| error.to_string())?;
    let name = format!("owo-git-agent{}", std::env::consts::EXE_SUFFIX);
    let program = own.with_file_name(name);
    let mut command = Command::new(&program);
    command.args(options);
    // Not a pipe: the service that is started keeps it open as well, so reading
    // it would only end together with the service.
    let words = std::env::temp_dir().join(format!("owo-git-agent-{}.txt", std::process::id()));
    if let Ok(file) = File::create(&words) {
        command.stderr(file);
    }
    let status = hide(&mut command).status();
    let said = std::fs::read(&words).unwrap_or_default();
    let _ = std::fs::remove_file(&words);
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(reason(&String::from_utf8_lossy(&said))
            .unwrap_or_else(|| format!("It ended at once ({status}). Please install it again."))),
        Err(error) => Err(format!(
            "{}: {error}\nPlease install it again.",
            program.display()
        )),
    }
}

/// What `main.rs` prints at the end. Warnings can stand in front of it.
fn reason(said: &str) -> Option<String> {
    const START: &str = "\nerror: ";
    let said = format!("\n{said}");
    let start = said.find(START)?;
    Some(said[start + START.len()..].trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_only_what_the_program_said_at_the_end() {
        let said = "WARN an error: 1\nerror: Git is not installed (00101_x)\nos error: 2\n";
        let wanted = "Git is not installed (00101_x)\nos error: 2";
        assert_eq!(reason(said).as_deref(), Some(wanted));
        assert_eq!(reason(""), None);
    }
}
