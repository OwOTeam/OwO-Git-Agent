//! Shows the interface in a window of its own, or in a browser tab.

use std::path::Path;
use std::process::{Command, Stdio};

use owo_git_engine::Result;
use owo_git_engine::store::Home;
use serde_json::{Value, json};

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

/// The page is also at this address. On Linux, Chrome names a window after its
/// address and ignores `--class`, so the address has to be one that no other
/// program on this computer uses.
pub const PAGE: &str = "owo-git-agent";

pub fn show(url: &str, browser_tab: bool, home: &Home) -> Result<()> {
    if !browser_tab {
        let profile = home.data.join("window");
        if cfg!(target_os = "linux") {
            style_frame(&profile);
        }
        let page = url.replacen("/#", &format!("/{PAGE}#"), 1);
        for browser in BROWSERS {
            let started = Command::new(browser)
                .arg(format!("--app={page}"))
                // A profile of its own keeps the window apart from the
                // browser's tabs, cookies and extensions.
                .arg(format!("--user-data-dir={}", profile.display()))
                .arg(format!("--class={}", class_for(browser)))
                .args(["--no-first-run", "--no-default-browser-check"])
                .arg("--window-size=1360,860")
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

/// How the desktop will name the window. The menu entry repeats it: only then
/// the task bar shows the name and the picture of this program.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn class() -> String {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let installed = |browser: &&&str| {
        std::env::split_paths(&paths).any(|folder| folder.join(browser).is_file())
    };
    class_for(BROWSERS.iter().find(installed).unwrap_or(&""))
}

/// Seen with Chrome 159 on Wayland. The other two follow the same rule.
fn class_for(browser: &str) -> String {
    let maker = if browser.contains("edge") {
        "msedge"
    } else if browser.contains("brave") {
        "brave"
    } else {
        "chrome"
    };
    format!("{maker}-127.0.0.1__{PAGE}-Default")
}

/// With the theme of the desktop, Chrome squeezes round buttons into a title
/// bar that is too low for them. Its own theme has plain ones and takes a
/// colour. This is only about the profile of this window.
fn style_frame(profile: &Path) {
    /// `#1E5FD1` with full opacity, as Chrome stores it: a signed number.
    const BLUE: i64 = -14_786_607;
    let file = profile.join("Default/Preferences");
    // While the window is open, Chrome would write its own values back.
    if std::fs::symlink_metadata(profile.join("SingletonLock")).is_ok() {
        return;
    }
    let mut settings: Value = std::fs::read(&file)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_else(|| json!({}));
    if !settings.is_object() || settings["browser"]["theme"]["user_color2"] == BLUE {
        return;
    }
    settings["extensions"]["theme"]["system_theme"] = json!(0);
    settings["browser"]["theme"]["user_color2"] = json!(BLUE);
    // The window works without this, so a failure is only worth a line.
    let written = std::fs::create_dir_all(profile.join("Default"))
        .and_then(|()| std::fs::write(&file, settings.to_string()));
    if let Err(error) = written {
        tracing::warn!(%error, "could not style the window");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_the_frame_once_and_keeps_everything_else() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("Default/Preferences");
        style_frame(folder.path());
        let read = || -> Value { serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap() };
        assert_eq!(read()["extensions"]["theme"]["system_theme"], 0);

        std::fs::write(
            &file,
            r#"{"profile":{"name":"x"},"extensions":{"theme":{"system_theme":1}}}"#,
        )
        .unwrap();
        style_frame(folder.path());
        assert_eq!(read()["profile"]["name"], "x");
        assert_eq!(read()["extensions"]["theme"]["system_theme"], 0);

        // What was chosen afterwards stays.
        let mut settings = read();
        settings["extensions"]["theme"]["system_theme"] = json!(1);
        std::fs::write(&file, settings.to_string()).unwrap();
        style_frame(folder.path());
        assert_eq!(read()["extensions"]["theme"]["system_theme"], 1);
    }

    #[test]
    fn the_name_of_the_window_depends_on_the_browser() {
        assert_eq!(
            class_for("google-chrome"),
            "chrome-127.0.0.1__owo-git-agent-Default"
        );
        assert_eq!(
            class_for("microsoft-edge"),
            "msedge-127.0.0.1__owo-git-agent-Default"
        );
    }
}
