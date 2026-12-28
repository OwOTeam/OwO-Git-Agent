//! Starts the program that lies next to it, without the window of a console.
//!
//! `owo-git-agent.exe` is used in a terminal, so it is a program of the console,
//! and Windows opens a window for such a program when a shortcut starts it. This
//! one is not, so the shortcuts lead here. Only Windows has this problem; on
//! other systems this is built, but not installed.
//!
//! Nobody sees what the program prints then, so this one shows why it failed, in
//! the language of the system.
//!
//! The hooks of an agent lead here as well (ADR-0060, ADR-0072). Then this one does all of
//! it alone: at each step, a second program would cost time for nothing.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../ask_copy.rs"]
mod ask_copy;

use std::ffi::OsString;
use std::fs::File;
use std::process::{Command, ExitCode};

use owo_git_domain::model::Language;
use owo_git_domain::opening::{ended_at_once, not_started, told};
use owo_git_engine::follow::answer_hook;
use owo_git_engine::hidden::hide;
use owo_git_engine::hold::answer_hold;

const TITLE: &str = "OwO! Git Agent (Community)";
/// A sign for a warning, and in front of all other windows. This is a message
/// box of the system, reached without another library. PowerShell knows the
/// language of the system, so it gets the words in all of them.
const SHOW: &str = r"
$text = switch -Wildcard ($PSUICulture) {
    'zh*' { $env:OWO_TEXT_ZH }
    'de*' { $env:OWO_TEXT_DE }
    default { $env:OWO_TEXT }
}
[void](New-Object -ComObject WScript.Shell).Popup($text, 0, $env:OWO_TITLE, 48 + 4096)
";

/// Waits for the other one, so that the pointer shows that something happens.
fn main() -> ExitCode {
    let options: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let Some(status) = ask_copy::refuse(&options) {
        return status;
    }
    if answer_hook(&options) || answer_hold(&options) {
        return ExitCode::SUCCESS;
    }
    let Err([english, chinese, german]) = start(&options) else {
        return ExitCode::SUCCESS;
    };
    // Nobody asked for it when the system starts it. It is in the log.
    if !options.iter().any(|option| option == "--in-tray") {
        let _ = hide(&mut Command::new("powershell"))
            .args(["-NoProfile", "-NonInteractive", "-Command", SHOW])
            .env("OWO_TITLE", TITLE)
            .env("OWO_TEXT", english)
            .env("OWO_TEXT_ZH", chinese)
            .env("OWO_TEXT_DE", german)
            .status();
    }
    ExitCode::FAILURE
}

/// Why it failed: in English, Chinese and German.
type Words = [String; 3];

fn in_all(words: impl Fn(Language) -> String) -> Words {
    [Language::English, Language::Chinese, Language::German].map(words)
}

fn start(options: &[OsString]) -> Result<(), Words> {
    let own = std::env::current_exe().map_err(|error| in_all(|_| error.to_string()))?;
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
        Ok(status) => Err(match reason(&String::from_utf8_lossy(&said)) {
            Some(said) => in_all(|language| told(&said, language)),
            None => in_all(|language| ended_at_once(&status.to_string(), language)),
        }),
        Err(error) => {
            let (program, error) = (program.display().to_string(), error.to_string());
            Err(in_all(|language| not_started(&program, &error, language)))
        }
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

    #[test]
    fn has_the_words_for_every_language_the_message_can_be_in() {
        let said = "error: Git is not installed or not in the PATH (00101_git_not_found)\n";
        let said = reason(said).unwrap();
        let [english, chinese, german] = in_all(|language| told(&said, language));
        assert_eq!(english, said);
        assert!(chinese.starts_with("没有安装 Git"), "{chinese}");
        assert!(german.starts_with("Git ist nicht installiert"), "{german}");
        for name in ["OWO_TEXT ", "OWO_TEXT_ZH ", "OWO_TEXT_DE ", "OWO_TITLE,"] {
            assert!(SHOW.contains(&format!("$env:{name}")), "{name}");
        }
    }
}
