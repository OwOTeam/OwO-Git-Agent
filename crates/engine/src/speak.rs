//! Shows a message of the system without a window of our own. Every system has
//! a program for that, so no library is needed.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::model::Language;
use tokio::process::Command;

use crate::store::Home;

/// A window looks once a minute while it is hidden, and tells it better.
const PATIENCE: Duration = Duration::from_secs(90);
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone)]
pub enum Speaker {
    /// Tests must not show anything on the screen of the user.
    Silent,
    System,
    /// A program that is called with the title and the text.
    Program(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub text: String,
}

/// A message in every language there are words for: English, Chinese and German.
#[derive(Debug)]
pub struct Words([Message; 3]);

impl Words {
    /// `language` is `None` if only the program that shows the message knows it,
    /// as on Windows.
    pub fn new(language: Option<Language>, write: impl Fn(Language) -> Message) -> Self {
        let all = [Language::English, Language::Chinese, Language::German];
        Words(all.map(|own| write(language.unwrap_or(own))))
    }

    /// For a program that knows no more about the language than this one.
    fn plain(&self) -> &Message {
        &self.0[0]
    }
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
    pub async fn say(&self, words: &Words) -> bool {
        let commands = match self {
            Speaker::Silent => return false,
            Speaker::Program(program) => {
                let Message { title, text } = words.plain();
                let mut command = Command::new(program);
                command.args([title, text]);
                vec![command]
            }
            Speaker::System => of_system(words),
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
fn of_system(words: &Words) -> Vec<Command> {
    let Message { title, text } = words.plain();
    const NAME: &str = "OwO! Git Agent (Community)";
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
fn of_system(words: &Words) -> Vec<Command> {
    let Message { title, text } = words.plain();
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

/// PowerShell knows the language of the system, so it gets the words in all of
/// them, as in `owo-git-agent-start`.
#[cfg(any(test, windows))]
const CHOOSE: &str = r"
$title, $text = switch -Wildcard ($PSUICulture) {
    'zh*' { $env:OWO_TITLE_ZH, $env:OWO_TEXT_ZH }
    'de*' { $env:OWO_TITLE_DE, $env:OWO_TEXT_DE }
    default { $env:OWO_TITLE, $env:OWO_TEXT }
}
";

/// The names are those that [`CHOOSE`] reads.
#[cfg(any(test, windows))]
fn variables(Words([english, chinese, german]): &Words) -> [(&'static str, &str); 6] {
    [
        ("OWO_TITLE", &english.title),
        ("OWO_TEXT", &english.text),
        ("OWO_TITLE_ZH", &chinese.title),
        ("OWO_TEXT_ZH", &chinese.text),
        ("OWO_TITLE_DE", &german.title),
        ("OWO_TEXT_DE", &german.text),
    ]
}

/// A program needs a name that Windows knows. PowerShell has one, and the parts
/// of the system for messages can only be reached from version 5, which every
/// Windows has.
#[cfg(windows)]
fn of_system(words: &Words) -> Vec<Command> {
    const SHOW: &str = r"
$manager = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$content = $manager::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
$lines = $content.GetElementsByTagName('text')
$lines.Item(0).AppendChild($content.CreateTextNode($title)) > $null
$lines.Item(1).AppendChild($content.CreateTextNode($text)) > $null
$message = New-Object Windows.UI.Notifications.ToastNotification $content
$name = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$manager::CreateToastNotifier($name).Show($message)
";
    let mut command = Command::new("powershell.exe");
    crate::hidden::hide(command.as_std_mut());
    let script = format!("$ErrorActionPreference = 'Stop'{CHOOSE}{SHOW}");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .envs(variables(words));
    vec![command]
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn of_system(_: &Words) -> Vec<Command> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(language: Option<Language>) -> Words {
        Words::new(language, |language| {
            let name = match language {
                Language::English => "english",
                Language::Chinese => "chinese",
                Language::German => "german",
            };
            Message {
                title: format!("{name} title"),
                text: format!("{name} text"),
            }
        })
    }

    #[test]
    fn a_known_language_is_the_only_one() {
        let said = words(Some(Language::German));
        for (name, value) in variables(&said) {
            assert!(value.starts_with("german "), "{name}: {value}");
        }
        assert_eq!(said.plain().title, "german title");
    }

    #[test]
    fn hands_over_all_of_them_if_only_the_system_knows() {
        let said = words(None);
        assert_eq!(said.plain().text, "english text");
        for (name, value) in variables(&said) {
            let language = match name.rsplit_once('_') {
                Some((_, "ZH")) => "chinese",
                Some((_, "DE")) => "german",
                _ => "english",
            };
            let part = if name.contains("TITLE") {
                "title"
            } else {
                "text"
            };
            assert_eq!(value, format!("{language} {part}"), "{name}");
            // Followed by a sign, so that one name is not found in a longer one.
            let read = [",", " "].map(|sign| format!("$env:{name}{sign}"));
            assert!(read.iter().any(|read| CHOOSE.contains(read)), "{name}");
        }
    }

    /// Prints what would be shown. Nothing appears on the screen.
    #[cfg(windows)]
    #[test]
    fn powershell_chooses_the_language_of_the_system() {
        for (culture, wanted) in [
            ("zh-CN", "chinese title|chinese text"),
            ("zh-Hant-TW", "chinese title|chinese text"),
            ("de-AT", "german title|german text"),
            ("en-GB", "english title|english text"),
            ("fr-FR", "english title|english text"),
        ] {
            let choose = CHOOSE.replace("$PSUICulture", &format!("'{culture}'"));
            let script = format!("$ErrorActionPreference = 'Stop'{choose}$title + '|' + $text");
            let mut command = std::process::Command::new("powershell.exe");
            let output = crate::hidden::hide(&mut command)
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .envs(variables(&words(None)))
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&output.stdout);
            assert_eq!(said.trim(), wanted, "{culture}: {output:?}");
        }
    }
}
