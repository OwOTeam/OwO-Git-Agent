//! Stands in for `git` where an agent works. Commands that only look go
//! straight to the real one. For the others, the service shows the user what
//! will happen and asks.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use owo_git_domain::git_command::{Effect, Operation, effect, parts, reads_input, spelled_out};
use owo_git_engine::Result;
use owo_git_engine::git::CHECKED;
use serde_json::json;

pub const URL: &str = "OWO_GIT_AGENT_TASK_URL";
pub const TOKEN: &str = "OWO_GIT_AGENT_TASK_TOKEN";
/// Git also takes a place from here. The service has to know it.
const PLACES: [(&str, &str); 2] = [("GIT_DIR", "--git-dir"), ("GIT_WORK_TREE", "--work-tree")];
/// Set for what Git itself starts, such as hooks. The user has agreed to the
/// command they belong to.
const INSIDE: &str = "OWO_GIT_AGENT_INSIDE";
/// Longer than the service waits for the user.
const TIMEOUT: Duration = Duration::from_secs(150);
/// The service listens, but is busy. If the greeting comes too late, the user
/// is asked about the first command twice.
const GREETING: Duration = Duration::from_secs(3);
const MISSING: &str = "OwO! Git Agent does not answer, so nothing was changed.";
const REFUSED: u8 = 1;
/// Conventional for "try again later".
const LATER: u8 = 75;

/// Whether this program was called as `git`.
pub fn is_called_git() -> bool {
    let name = std::env::args_os().next().map(PathBuf::from);
    let name = name.as_deref().and_then(Path::file_stem);
    name.is_some_and(|name| name == "git")
}

/// Puts a second name for this program into a folder of its own.
pub fn install(data: &Path) -> Result<PathBuf> {
    let folder = data.join("bin");
    std::fs::create_dir_all(&folder)?;
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let link = folder.join(name);
    let program = std::env::current_exe()?;
    if std::fs::canonicalize(&link).ok() != std::fs::canonicalize(&program).ok() {
        let _ = std::fs::remove_file(&link);
        #[cfg(unix)]
        std::os::unix::fs::symlink(&program, &link)?;
        // Links need a permission there.
        #[cfg(not(unix))]
        std::fs::copy(&program, &link)?;
    }
    Ok(folder)
}

pub async fn run() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(git) = real_git() else {
        eprintln!("git: command not found");
        return ExitCode::from(127);
    };
    let words: Vec<String> = args
        .iter()
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let words = without_short_names(&git, words);
    let operation = match effect(&words) {
        Effect::Looks => {
            let _ = greet();
            return start(&git, &args, None, &[]);
        }
        Effect::Does(operation) => operation,
        // Whatever it is, somebody has to look at it.
        Effect::Unknown => Operation::Other,
    };
    // Agents keep lists of files of their own, which are not the user's.
    let own_index = std::env::var_os("GIT_INDEX_FILE").is_some();
    if std::env::var_os(INSIDE).is_some() || (own_index && operation == Operation::Stage) {
        // Skip the duplicate question, but still verify the service for writes.
        if let Err(reason) = greet() {
            eprintln!("fatal: {reason}");
            return ExitCode::from(REFUSED);
        }
        return start(&git, &args, None, &[]);
    }
    let words = with_places(words, |name| std::env::var(name).ok());
    let input = reads_input(&words).then(|| {
        let mut input = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut input);
        input
    });
    match ask(&words, input.as_deref().unwrap_or_default()).await {
        // The hook would only ask about the same secrets once more.
        Answer::Go { checked: true } => start(&git, &args, input, &[INSIDE, CHECKED]),
        Answer::Go { .. } => start(&git, &args, input, &[INSIDE]),
        Answer::No(reason) => {
            eprintln!("fatal: {reason}");
            ExitCode::from(REFUSED)
        }
        Answer::Wait => {
            eprintln!(
                "The user is still looking at a preview of this command. \
                 Run exactly the same command again to go on waiting."
            );
            ExitCode::from(LATER)
        }
    }
}

enum Answer {
    Go { checked: bool },
    No(String),
    Wait,
}

// The turn directory above bin holds the gate. Never use an approval
// URL or a credential supplied by project settings.
fn gate() -> Option<owo_git_engine::hold::Gate> {
    let name = PathBuf::from(std::env::args_os().next()?);
    let path = if name.is_absolute() {
        name
    } else {
        let paths = std::env::var_os("PATH")?;
        #[cfg(windows)]
        let name = name.with_extension("exe");
        std::env::split_paths(&paths)
            .map(|p| p.join(&name))
            .find(|p| p.is_file())?
    };
    let folder = path.parent()?;
    if !folder.is_absolute() || !folder.ends_with("bin") {
        return None;
    }
    owo_git_engine::hold::Gate::find(&owo_git_engine::store::Home::isolated_in(folder.parent()?))
}

fn greet() -> std::result::Result<(), &'static str> {
    let gate = gate().ok_or(MISSING)?;
    let body = r#"{"args":["status"],"folder":".","input":"","editor":false}"#;
    let answer = gate.git_answer(body, GREETING)?;
    if answer["verdict"] != "go" {
        return Err(MISSING);
    }
    Ok(())
}

async fn ask(args: &[String], input: &[u8]) -> Answer {
    let Some(gate) = gate() else {
        return Answer::No(MISSING.into());
    };
    let editor = ["GIT_EDITOR", "GIT_SEQUENCE_EDITOR"];
    let body = json!({
        "args": args,
        "folder": std::env::current_dir().unwrap_or_default(),
        "input": String::from_utf8_lossy(input),
        "editor": editor.iter().any(|name| std::env::var(name).is_ok_and(starts_something)),
    });
    let answer = match gate.git_answer(&body.to_string(), TIMEOUT) {
        Ok(reply) => reply,
        Err(reason) => return Answer::No(reason.into()),
    };
    match answer["verdict"].as_str() {
        Some("go") => Answer::Go {
            checked: answer["checked"] == true,
        },
        Some("wait") => Answer::Wait,
        Some("no") => Answer::No(answer["reason"].as_str().unwrap_or_default().to_owned()),
        // An error of the service, such as a folder that is gone.
        _ => {
            let reason = answer["message"].as_str();
            Answer::No(reason.unwrap_or("The preview did not work.").to_owned())
        }
    }
}

/// `true` and `:` only say that nobody should be asked.
fn starts_something(editor: String) -> bool {
    !matches!(editor.trim(), "" | "true" | ":" | "cat")
}

/// Writes the places that the environment names in front of the command. What
/// the command says itself comes later, so it still counts.
fn with_places(words: Vec<String>, set: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let named = PLACES.iter().filter_map(|(name, option)| {
        let place = set(name).filter(|place| !place.is_empty())?;
        Some(format!("{option}={place}"))
    });
    named.chain(words).collect()
}

/// Replaces a name somebody has defined by what it stands for. That can be a
/// line for the shell, which begins with `!`. Git puts its own folder first
/// for it, so the commands in it never come here, and the line is asked about.
fn without_short_names(git: &Path, words: Vec<String>) -> Vec<String> {
    if effect(&words) != Effect::Unknown {
        return words;
    }
    let Some(found) = parts(&words) else {
        return words;
    };
    let name = format!("alias.{}", found.name);
    let output = Command::new(git).args(["config", "--get", &name]).output();
    let meaning = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    spelled_out(&words, &meaning.unwrap_or_default())
}

/// The next `git` in the path that is not this program.
fn real_git() -> Option<PathBuf> {
    let own = std::env::current_exe().ok()?.canonicalize().ok()?;
    let own_folder = std::env::args_os().next().map(PathBuf::from);
    let own_folder = own_folder
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_owned);
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .filter(|folder| Some(folder) != own_folder.as_ref())
        .map(|folder| folder.join(name))
        .find(|file| {
            // On Windows it is a copy with the same length and not a link.
            let size = |file: &Path| std::fs::metadata(file).map(|info| info.len()).ok();
            file.is_file()
                && file.canonicalize().ok().as_ref() != Some(&own)
                && (cfg!(unix) || size(file) != size(&own))
        })
}

/// `agreed`: what this command starts itself belongs to it, such as hooks.
fn start(git: &Path, args: &[OsString], input: Option<Vec<u8>>, said: &[&str]) -> ExitCode {
    let mut command = Command::new(git);
    command.args(args);
    command.envs(said.iter().map(|name| (name, "1")));
    let Some(input) = input else {
        return end(command.status());
    };
    let child = command.stdin(Stdio::piped()).spawn();
    end(child.and_then(|mut child| {
        if let Some(mut stdin) = child.stdin.take() {
            // Git may have read enough before the end.
            let _ = stdin.write_all(&input);
        }
        child.wait()
    }))
}

fn end(status: std::io::Result<std::process::ExitStatus>) -> ExitCode {
    match status {
        Ok(status) => ExitCode::from(status.code().unwrap_or(128).clamp(0, 255) as u8),
        Err(error) => {
            eprintln!("git: {error}");
            ExitCode::from(127)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_editor_starts_something() {
        assert!(starts_something("sed -i s/pick/drop/".into()) && !starts_something("true".into()));
    }

    #[test]
    fn tells_the_service_what_the_environment_says() {
        let words = || vec!["reset".to_owned()];
        let set = |name: &str| (name == "GIT_DIR").then(|| "../.git".to_owned());
        assert_eq!(with_places(words(), set), ["--git-dir=../.git", "reset"]);
        assert_eq!(with_places(words(), |_| Some(String::new())), words());
    }

    #[test]
    #[cfg(unix)]
    fn is_installed_once_under_the_name_of_git() {
        let data = tempfile::tempdir().unwrap();
        let folder = install(data.path()).unwrap();
        assert_eq!(install(data.path()).unwrap(), folder);
        let link = std::fs::read_link(folder.join("git")).unwrap();
        assert_eq!(link, std::env::current_exe().unwrap());
    }
}
