//! Opens the interface. The service keeps running in the background, so the
//! terminal is free again and the next start is faster.

use std::io::IsTerminal;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use owo_git_domain::opening::{GET_GIT, old_git, see_logs, told};
use owo_git_domain::release::is_too_old;
use owo_git_engine::git::git_version;
use owo_git_engine::language::of_system;
use owo_git_engine::speak::{Message, Speaker, Words};
use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};

use crate::cli::OpenOptions;
use crate::client::{self, Running};
use crate::{desktop, install, logging, window};

/// Longer than `LAST_ENDS_WITHIN`: a new service waits for the one before it.
const START_TRIES: u32 = 150;
const TRY_EVERY: Duration = Duration::from_millis(100);

/// Opens the interface. From the menu of the system, nobody sees what is
/// printed, so a failure is told in another way, and in the language of the
/// system: here on Linux and macOS, by the starter on Windows. At the start of
/// the system it only goes into the log.
pub async fn open(port: u16, options: &OpenOptions) -> Result<()> {
    let home = Home::locate()?;
    let mut log = None;
    if options.in_tray {
        log = logging::to_console_and_file(&logging::folder(&home)).ok();
    } else {
        logging::to_console();
    }
    let opened = show(port, options, &home).await;
    if let Err(error) = &opened {
        if options.in_tray {
            tracing::error!(code = error.code, detail = error.detail, "not opened");
        } else if cfg!(unix) && !std::io::stderr().is_terminal() {
            let said = crate::in_words(error);
            let words = Words::new(of_system(), |language| Message {
                title: install::SHOWN.to_owned(),
                text: told(&said, language),
            });
            Speaker::of(&home).say(&words).await;
        }
    }
    drop(log);
    opened
}

async fn show(port: u16, options: &OpenOptions, home: &Home) -> Result<()> {
    // Relative to where the command was typed, not to where the service runs.
    let path = options.path.as_deref().map(std::path::absolute);
    let path = path.transpose()?;
    if options.wait {
        // If it does not come, it is started below.
        let _ = wait_for_service(port, home).await;
    }
    if matches!(client::find(port).await?, Running::No) {
        // The service would end at once, and only its log would say why.
        check_git().await?;
        start(&std::env::current_exe()?, port)?;
        wait_for_service(port, home).await?;
    }
    let url = client::link(port, home, path.as_deref()).await?;
    let shown = !options.browser && desktop::show(&url, home, options.in_tray).await;
    if shown || options.in_tray {
        return Ok(());
    }
    window::show(&url, options.browser, home)
}

async fn check_git() -> Result<()> {
    let found = git_version().await.map_err(|error| match error.code {
        "git_not_found" => EngineError::new("git_not_found", GET_GIT),
        _ => error,
    })?;
    // Only on Windows, where the menu finds the same Git as a terminal. On macOS
    // it finds the old one of Apple, whatever the user has installed.
    if cfg!(windows) && is_too_old(&found) {
        return Err(EngineError::new("git_too_old", old_git(&found)));
    }
    Ok(())
}

/// Starts a program as the service, independent of this process.
pub fn start(program: &Path, port: u16) -> Result<Child> {
    let mut command = Command::new(program);
    command.args(["serve", "--port", &port.to_string()]);
    detach(&mut command);
    Ok(command.spawn()?)
}

/// Brings back the window of a program that was replaced.
pub fn reopen(program: &Path, port: u16, options: &[&str]) -> Result<()> {
    let mut command = Command::new(program);
    command.args(["open", "--port", &port.to_string()]);
    command.args(options);
    detach(&mut command);
    command.spawn()?;
    Ok(())
}

/// For something that goes on after this process has ended.
pub fn detach(command: &mut Command) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Ctrl+C in the terminal must not reach it.
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        // Without this a console window would stay open.
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        // Windows does not let a folder be moved while a process is in it, and a
        // pin in the taskbar begins in the folder that every installation replaces.
        let folders = directories::BaseDirs::new();
        if let Some(home) = folders.filter(|folders| folders.home_dir().is_dir()) {
            command.current_dir(home.home_dir());
        }
    }
}

pub async fn wait_for_service(port: u16, home: &Home) -> Result<()> {
    for _ in 0..START_TRIES {
        if matches!(client::find(port).await?, Running::Yes) {
            return Ok(());
        }
        tokio::time::sleep(TRY_EVERY).await;
    }
    let logs = logging::folder(home).display().to_string();
    Err(EngineError::new("start_failed", see_logs(&logs)))
}
