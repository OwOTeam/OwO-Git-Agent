//! Shows the interface in a window of its own, or in a browser tab.

use std::process::{Command, Stdio};

use owo_git_engine::Result;
use owo_git_engine::store::Home;

/// Browsers that can open a page without tabs and address bar.
#[cfg(target_os = "linux")]
const BROWSERS: &[&str] = &[
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
    "brave-browser",
];
#[cfg(windows)]
const BROWSERS: &[&str] = &[
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
];
#[cfg(target_os = "macos")]
const BROWSERS: &[&str] = &[
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
];

pub fn show(url: &str, browser_tab: bool, home: &Home) -> Result<()> {
    if !browser_tab {
        for browser in BROWSERS {
            let started = Command::new(browser)
                .arg(format!("--app={url}"))
                // A profile of its own keeps the window apart from the
                // browser's tabs, cookies and extensions.
                .arg(format!(
                    "--user-data-dir={}",
                    home.data.join("window").display()
                ))
                .args(["--class=owo-git-agent", "--no-first-run"])
                .args(["--no-default-browser-check", "--window-size=1360,860"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            if started.is_ok() {
                return Ok(());
            }
        }
    }
    if let Err(error) = open::that_detached(url) {
        tracing::warn!(%error, "could not open a browser");
        println!("Open this link within 10 minutes (it works once):\n{url}");
    }
    Ok(())
}
