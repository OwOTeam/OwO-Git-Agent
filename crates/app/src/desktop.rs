//! The desktop shell: a window of our own instead of a borrowed one of Chrome.
//! It is a second program (`desktop/`) that lies next to this one. Everything
//! works without it, so whatever goes wrong here ends in the other window.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

use owo_git_engine::store::Home;
use tokio::task::spawn_blocking;

use crate::launch::detach;

/// Other place of the shell, for development.
const VARIABLE: &str = "OWO_GIT_AGENT_SHELL";
/// A shell that cannot run ends at once.
const TRIES: u32 = 50;
const TRY_EVERY: Duration = Duration::from_millis(50);
/// How the shell ends if it told another one to close (`desktop/src/main.ts`).
const TOLD: i32 = 3;
const LEAVES_WITHIN: Duration = Duration::from_millis(300);

/// Where the shell lies, seen from the installed program.
#[cfg(target_os = "linux")]
pub const FOLDER: &str = "../lib/owo-git-agent";
#[cfg(windows)]
pub const FOLDER: &str = "window";
#[cfg(target_os = "macos")]
pub const FOLDER: &str = "../Resources/window";

#[cfg(target_os = "linux")]
const PROGRAM: &str = "owo-git-agent-window";
#[cfg(windows)]
const PROGRAM: &str = "owo-git-agent-window.exe";
#[cfg(target_os = "macos")]
const PROGRAM: &str = "OwO! Git Agent.app/Contents/MacOS/owo-git-agent-window";

/// The program of the shell in this folder.
pub fn program_in(folder: &Path) -> PathBuf {
    folder.join(PROGRAM)
}

/// The shell that belongs to this program, if there is one.
fn locate() -> Option<PathBuf> {
    let program = match std::env::var_os(VARIABLE) {
        Some(program) => PathBuf::from(program),
        None => {
            let own = std::env::current_exe().ok()?;
            program_in(&own.parent()?.join(FOLDER))
        }
    };
    program.is_file().then_some(program)
}

/// Opens the page in the shell. `false` if there is none or it does not run.
pub async fn show(url: &str, home: &Home, in_tray: bool) -> bool {
    let Some(shell) = locate() else {
        return false;
    };
    let mut command = command(&shell, home);
    command.arg(format!("--link={url}"));
    if in_tray {
        command.arg("--in-tray");
    }
    // Later, the system may start the shell by itself, for example from the Dock.
    if let Ok(own) = std::env::current_exe() {
        command.arg(format!("--program={}", own.display()));
    }
    match command.spawn() {
        Ok(child) => stays(child).await,
        Err(error) => {
            tracing::warn!(%error, "the desktop window did not start");
            false
        }
    }
}

/// Closes the window, also one in the tray, and waits until it is gone.
/// Returns whether there was one. `shell` is the folder of the installed one,
/// because this may run in a copy of the program that lies elsewhere.
pub async fn leave(shell: &Path, home: &Home) -> bool {
    let program = program_in(shell);
    let mut found = false;
    for _ in 0..TRIES {
        // The shell knows by itself whether another one runs, and ends at once.
        let mut command = command(&program, home);
        let Ok(mut child) = command.arg("--leave").spawn() else {
            return found;
        };
        let status = spawn_blocking(move || child.wait()).await;
        let told = matches!(status, Ok(Ok(status)) if status.code() == Some(TOLD));
        if !told {
            return found;
        }
        found = true;
        tokio::time::sleep(LEAVES_WITHIN).await;
    }
    tracing::warn!("the desktop window does not close");
    found
}

/// Even an extracted window uses this folder, and it may outlive its service.
pub fn was_used(home: &Home) -> bool {
    data_folder(home).is_dir()
}

fn data_folder(home: &Home) -> PathBuf {
    home.data.join("desktop")
}

fn command(shell: &Path, home: &Home) -> Command {
    let mut command = Command::new(shell);
    detach(&mut command);
    command.arg(format!("--data={}", data_folder(home).display()));
    command
}

/// Whether it still runs after a moment, or has passed the link on to a window
/// that is already open.
async fn stays(mut child: Child) -> bool {
    for _ in 0..TRIES {
        match child.try_wait() {
            Ok(None) => tokio::time::sleep(TRY_EVERY).await,
            Ok(Some(status)) if status.success() => return true,
            Ok(Some(status)) => {
                tracing::warn!(%status, "the desktop window ended at once");
                if let Some(hint) = std::env::current_exe().ok().and_then(|own| hint(&own)) {
                    println!("{hint}");
                }
                return false;
            }
            Err(_) => return true,
        }
    }
    true
}

/// Ubuntu lets only programs it knows build a sandbox, and without one the
/// shell refuses to run. Turning the sandbox off would be easy and wrong: the
/// window shows texts and pictures from repositories of strangers.
/// `program` is the installed one, next to which the shell lies.
#[cfg(target_os = "linux")]
pub fn hint(program: &Path) -> Option<String> {
    let setting = "/proc/sys/kernel/apparmor_restrict_unprivileged_userns";
    let restricted = std::fs::read_to_string(setting).is_ok_and(|text| text.trim() == "1");
    if !restricted || Path::new(PROFILE).exists() {
        return None;
    }
    let rule = program.parent()?.join(FOLDER).join(RULE);
    let rule = rule.canonicalize().ok()?;
    Some(format!(
        "Ubuntu does not let the desktop window build its sandbox yet, so the window of\n\
         the browser is used. To allow it, run this once:\n\n  \
         sudo install -m 644 '{}' {PROFILE} && sudo apparmor_parser -r {PROFILE}\n",
        rule.display()
    ))
}

#[cfg(not(target_os = "linux"))]
pub fn hint(_program: &Path) -> Option<String> {
    None
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const PROFILE: &str = "/etc/apparmor.d/owo-git-agent";
/// Name of the rule in the folder of the shell.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const RULE: &str = "apparmor.profile";

/// The same rule that packages of other programs of this kind bring along.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn rule(program: &Path) -> String {
    format!(
        "abi <abi/4.0>,\n\
         include <tunables/global>\n\n\
         profile owo-git-agent \"{}\" flags=(unconfined) {{\n  \
         userns,\n\n  \
         include if exists <local/owo-git-agent>\n\
         }}\n",
        program.display()
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[allow(clippy::unwrap_used)]
    fn run(script: &str) -> Child {
        Command::new("sh").args(["-c", script]).spawn().unwrap()
    }

    #[tokio::test]
    async fn notices_a_window_that_cannot_run() {
        assert!(!stays(run("exit 133")).await);
        // It told the open window to come forward.
        assert!(stays(run("exit 0")).await);
        let mut child = run("sleep 5");
        let id = child.id().to_string();
        assert!(child.try_wait().unwrap().is_none());
        assert!(stays(child).await);
        let _ = Command::new("kill").arg(id).status();
    }

    #[test]
    fn the_rule_names_one_program() {
        let rule = rule(Path::new("/home/me/a b/window"));
        assert!(rule.contains("profile owo-git-agent \"/home/me/a b/window\" flags=(unconfined)"));
        assert!(rule.contains("\n  userns,\n"));
    }
}
