//! Installs this program, also over one that runs, and removes it. New files
//! alone would change nothing: the service goes on as the old program until it
//! ends, also if there are no files any more.
//!
//! An update (`replace.rs`) calls `install` of the new version too. By then its
//! service has ended, so none is found here and only the files are replaced.

use std::path::Path;
use std::time::{Duration, Instant};

use owo_git_engine::store::Home;
use owo_git_engine::workspace::remove_hooks;
use owo_git_engine::{EngineError, Result};

use crate::replace::wait_until_gone;
use crate::{client, desktop, install, launch};

/// For a Git command that is running. After that, the user decides.
const GIT_ENDS_WITHIN: Duration = Duration::from_secs(60);
const LOOK_AGAIN: Duration = Duration::from_millis(200);

enum Service {
    None,
    /// With what would be broken off, if it can say so.
    Ours(Option<Vec<String>>),
    /// Of other settings, or something that does not answer as it should.
    Other(EngineError),
}

pub async fn install(port: u16, shell: Option<&Path>, force: bool) -> Result<()> {
    let home = Home::locate()?;
    let service = find(port, &home, force).await;
    if !force {
        may_end(&service)?;
    }
    let ours = matches!(service, Service::Ours(_));
    // Windows does not replace the files of a window that is open.
    let closes = ours || (cfg!(windows) && shell.is_some());
    let had_window = match install::installed_shell() {
        Some(old) if closes => desktop::leave(&old, &home).await,
        _ => false,
    };
    let result = put_in_place(port, shell, &service, &home).await;
    if had_window {
        // Also after a failure: then the old program is still there.
        launch::reopen(&install::installed()?, port, &[])?;
    }
    result
}

/// The files come last here: whatever still ran without them could not go on.
pub async fn uninstall(port: u16, force: bool) -> Result<()> {
    let home = Home::locate()?;
    let service = find(port, &home, force).await;
    if !force {
        may_end(&service)?;
        if let Service::Other(error) = &service
            && error.code == "signed_out"
        {
            let text = "It uses other settings, so it cannot be ended from here. End it there,\n\
                        or remove the program anyway with --force.";
            return Err(EngineError::new("service_busy", text));
        }
    }
    if let Some(shell) = install::installed_shell() {
        desktop::leave(&shell, &home).await;
    }
    if matches!(service, Service::Ours(_)) {
        client::quit(port, &home).await?;
        wait_until_gone(port).await?;
    }
    install::uninstall()?;
    // It is still installed if that failed. A hook without a program is quiet on
    // Linux and macOS, but on Windows Claude Code would complain at each step.
    for folder in remove_hooks(&home) {
        println!("The hook of this program is still in {}.", folder.display());
    }
    Ok(())
}

/// The files come first. If they cannot be replaced, the old service was never
/// away.
async fn put_in_place(
    port: u16,
    shell: Option<&Path>,
    service: &Service,
    home: &Home,
) -> Result<()> {
    install::install(shell)?;
    match service {
        Service::None => return Ok(()),
        Service::Other(error) => {
            println!("\n{}", left_alone(port, error));
            return Ok(());
        }
        Service::Ours(_) => {}
    }
    println!("The program was running. It starts again as the new version ...");
    match client::quit(port, home).await {
        Err(error) if error.code == "signed_out" => {
            println!("\n{}", left_alone(port, &error));
            return Ok(());
        }
        done => done?,
    }
    wait_until_gone(port).await?;
    install::tidy();
    launch::start(&install::installed()?, port)?;
    launch::wait_for_service(port, home).await?;
    println!("It runs.");
    Ok(())
}

/// Git is never broken off, so this waits for it. While the old service were
/// still busy with it, the new one would already write to the same files.
async fn find(port: u16, home: &Home, force: bool) -> Service {
    match client::version(port).await {
        Ok(None) => return Service::None,
        Ok(Some(_)) => {}
        Err(error) => return Service::Other(error),
    }
    let started = Instant::now();
    loop {
        let unfinished = match client::unfinished(port, home).await {
            Ok(unfinished) => unfinished,
            Err(error) => return Service::Other(error),
        };
        let reasons = unfinished.as_deref().unwrap_or_default();
        let git = reasons.iter().any(|reason| reason == "git");
        // Something else is in the way as well, so waiting would not help.
        let hopeless = reasons.len() > 1 && !force;
        if !git || hopeless || started.elapsed() > GIT_ENDS_WITHIN {
            return Service::Ours(unfinished);
        }
        tokio::time::sleep(LOOK_AGAIN).await;
    }
}

fn may_end(service: &Service) -> Result<()> {
    match service {
        Service::Ours(unfinished) => match in_the_way(unfinished.as_deref()) {
            Some(detail) => Err(EngineError::new("service_busy", detail)),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// What to tell somebody whose work would be broken off.
fn in_the_way(unfinished: Option<&[String]>) -> Option<String> {
    let Some(reasons) = unfinished else {
        return Some(
            "It is an older version that cannot say whether something is unfinished. If nothing is,\n\
             run this again with --force."
                .to_owned(),
        );
    };
    if reasons.is_empty() {
        return None;
    }
    let lines: String = reasons
        .iter()
        .map(|reason| {
            let text = match reason.as_str() {
                "git" => "Git is at work",
                "answers" => "the AI is writing an answer",
                "tasks" => "an agent is working on a task",
                "terminals" => "a command is running in a terminal",
                "text" => "the window has text that is not saved",
                // A later version may know more.
                other => other,
            };
            format!("- {text}\n")
        })
        .collect();
    Some(format!(
        "{lines}Nothing was changed. Finish it and run this again, or add --force to break it off."
    ))
}

fn left_alone(port: u16, error: &EngineError) -> String {
    if error.code == "signed_out" {
        return format!(
            "The program that runs on port {port} uses other settings and was left alone. It becomes\n\
             the new version when it is started the next time."
        );
    }
    format!(
        "Something on port {port} does not answer as this program does, and was left alone. If it is\n\
         an older version that hangs, end the process \"owo-git-agent\" and open the program again."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_in_the_way_and_how_to_go_on() {
        assert_eq!(in_the_way(Some(&[])), None);
        let reasons = ["tasks", "text", "something new"].map(str::to_owned);
        let text = in_the_way(Some(&reasons)).unwrap();
        for part in [
            "- an agent is working on a task\n",
            "- the window has text that is not saved\n",
            "- something new\n",
            "--force",
        ] {
            assert!(text.contains(part), "{text}");
        }
        assert!(in_the_way(None).unwrap().contains("--force"));
    }
}
