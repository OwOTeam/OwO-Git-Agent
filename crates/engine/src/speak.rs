//! Shows a message of the system without a window of our own. Every system has
//! a program for that, so no library is needed.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::store::Home;

/// A window looks once a minute while it is hidden, and tells it better.
const PATIENCE: Duration = Duration::from_secs(90);
const TIMEOUT: Duration = Duration::from_secs(20);

pub enum Speaker {
    /// Tests must not show anything on the screen of the user.
    Silent,
    System,
    /// A program that is called with the title and the text.
    Program(PathBuf),
}

impl Speaker {
    pub fn of(home: &Home) -> Self {
        match std::env::var_os("OWO_GIT_AGENT_SPEAKER") {
            Some(program) => Speaker::Program(program.into()),
            None if home.isolated => Speaker::Silent,
            None => Speaker::System,
        }
    }

    pub fn through(program: &Path) -> Self {
        Speaker::Program(program.to_owned())
    }

    /// How long a window has time to tell it first. `None` if this never speaks.
    pub fn patience(&self) -> Option<Duration> {
        match self {
            Speaker::Silent => None,
            Speaker::System => Some(PATIENCE),
            Speaker::Program(_) => Some(Duration::ZERO),
        }
    }

    /// Whether some program took the message.
    pub async fn say(&self, title: &str, text: &str) -> bool {
        let commands = match self {
            Speaker::Silent => return false,
            Speaker::Program(program) => {
                let mut command = Command::new(program);
                command.args([title, text]);
                vec![command]
            }
            Speaker::System => of_system(title, text),
        };
        for mut command in commands {
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            let status = tokio::time::timeout(TIMEOUT, command.status()).await;
            if matches!(status, Ok(Ok(status)) if status.success()) {
                return true;
            }
        }
        false
    }
}

/// The first one that works is enough.
#[cfg(target_os = "linux")]
fn of_system(title: &str, text: &str) -> Vec<Command> {
    const NAME: &str = "OwO! Git Agent";
    // Some desktops read the text as HTML. The title is always plain.
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    let mut libnotify = Command::new("notify-send");
    libnotify
        .args(["--urgency=critical", "--app-name", NAME, "--", title])
        .arg(&text);
    let quoted = |text: &str| format!("{text:?}");
    let mut glib = Command::new("gdbus");
    glib.args([
        "call",
        "--session",
        "--dest=org.freedesktop.Notifications",
        "--object-path=/org/freedesktop/Notifications",
        "--method=org.freedesktop.Notifications.Notify",
        "--",
    ])
    .args([
        &quoted(NAME),
        "uint32 0",
        "''",
        &quoted(title),
        &quoted(&text),
    ])
    .args(["@as []", "{'urgency': <byte 2>}", "0"]);
    vec![libnotify, glib]
}

/// The system shows it as a message of the Script Editor, and only if the user
/// allows messages of that program.
#[cfg(target_os = "macos")]
fn of_system(title: &str, text: &str) -> Vec<Command> {
    let mut command = Command::new("/usr/bin/osascript");
    // As arguments, the words cannot become part of the script.
    command.args([
        "-e",
        "on run words",
        "-e",
        "display notification (item 2 of words) with title (item 1 of words)",
        "-e",
        "end run",
        title,
        text,
    ]);
    vec![command]
}

/// A program needs a name that Windows knows. PowerShell has one, and the parts
/// of the system for messages can only be reached from version 5, which every
/// Windows has.
#[cfg(windows)]
fn of_system(title: &str, text: &str) -> Vec<Command> {
    const SCRIPT: &str = r"
$ErrorActionPreference = 'Stop'
$manager = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$content = $manager::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
$lines = $content.GetElementsByTagName('text')
$lines.Item(0).AppendChild($content.CreateTextNode($env:OWO_TITLE)) > $null
$lines.Item(1).AppendChild($content.CreateTextNode($env:OWO_TEXT)) > $null
$message = New-Object Windows.UI.Notifications.ToastNotification $content
$name = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$manager::CreateToastNotifier($name).Show($message)
";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("OWO_TITLE", title)
        .env("OWO_TEXT", text)
        .creation_flags(CREATE_NO_WINDOW);
    vec![command]
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn of_system(_: &str, _: &str) -> Vec<Command> {
    Vec::new()
}
