//! Opens the interface. The service keeps running in the background, so the
//! terminal is free again and the next start is faster.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};

use crate::client::{self, Running};
use crate::{desktop, logging, window};

const START_TRIES: u32 = 100;
const TRY_EVERY: Duration = Duration::from_millis(100);

pub async fn open(port: u16, path: Option<&Path>, browser_tab: bool) -> Result<()> {
    // Relative to where the command was typed, not to where the service runs.
    let path = path.map(std::path::absolute).transpose()?;
    let home = Home::locate()?;
    if matches!(client::find(port).await?, Running::No) {
        start_service(port)?;
        wait_for_service(port, &home).await?;
    }
    let url = client::link(port, &home, path.as_deref()).await?;
    if !browser_tab && desktop::show(&url, &home).await {
        return Ok(());
    }
    window::show(&url, browser_tab, &home)
}

/// Starts this program again as the service, independent of this process.
fn start_service(port: u16) -> Result<()> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["serve", "--port", &port.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Ctrl+C in the terminal must not reach the service.
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        // Without this a console window would stay open.
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    command.spawn()?;
    Ok(())
}

async fn wait_for_service(port: u16, home: &Home) -> Result<()> {
    for _ in 0..START_TRIES {
        if matches!(client::find(port).await?, Running::Yes) {
            return Ok(());
        }
        tokio::time::sleep(TRY_EVERY).await;
    }
    let logs = logging::folder(home).display().to_string();
    Err(EngineError::new("start_failed", format!("see {logs}")))
}
