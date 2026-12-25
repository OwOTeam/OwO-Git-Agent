//! Starts the program that lies next to it, without the window of a console.
//!
//! `owo-git-agent.exe` is used in a terminal, so it is a program of the console,
//! and Windows opens a window for such a program when a shortcut starts it. This
//! one is not, so the shortcuts lead here. Only Windows has this problem; on
//! other systems this is built, but not installed.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::{Command, ExitCode};

use owo_git_engine::hidden::hide;

/// Waits for the other one, so that the pointer shows that something happens.
fn main() -> ExitCode {
    let Ok(own) = std::env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let name = format!("owo-git-agent{}", std::env::consts::EXE_SUFFIX);
    let mut command = Command::new(own.with_file_name(name));
    command.args(std::env::args_os().skip(1));
    match hide(&mut command).status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
