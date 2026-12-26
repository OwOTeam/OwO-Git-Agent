//! Stands in for `git` where an agent works. Commands that only look go
//! straight to the real one. For the others, the service shows the user what
//! will happen and asks.

use std::ffi::OsString;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use owo_git_domain::git_command::{Effect, Operation, effect, parts, places};
use owo_git_engine::Result;
use owo_git_engine::git::{CHECKED, is_apart};
use serde_json::{Value, json};

pub const URL: &str = "OWO_GIT_AGENT_TASK_URL";
pub const TOKEN: &str = "OWO_GIT_AGENT_TASK_TOKEN";
/// Where the agent works for the user.
const FOLDER: &str = "OWO_GIT_AGENT_TASK_FOLDER";
/// Git also takes a place from here. The service has to know it.
const PLACES: [(&str, &str); 2] = [("GIT_DIR", "--git-dir"), ("GIT_WORK_TREE", "--work-tree")];
/// Set for what Git itself starts, such as hooks. The user has agreed to the
/// command they belong to.
const INSIDE: &str = "OWO_GIT_AGENT_INSIDE";
/// Longer than the service waits for the user.
const TIMEOUT: Duration = Duration::from_secs(150);
/// Nobody listens there: go on at once.
const NEARBY: Duration = Duration::from_millis(300);
/// The service listens, but is busy. If the greeting comes too late, the user
/// is asked about the first command twice.
const GREETING: Duration = Duration::from_secs(3);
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
            greet();
            return start(&git, &args, None, &[]);
        }
        Effect::Does(operation) => operation,
        // Whatever it is, somebody has to look at it.
        Effect::Unknown => Operation::Other,
    };
    // Agents keep lists of files of their own, which are not the user's.
    let own_index = std::env::var_os("GIT_INDEX_FILE").is_some();
    if std::env::var_os(INSIDE).is_some() || (own_index && operation == Operation::Stage) {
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
        // Nobody can be asked from in there. What is about the project has to get
        // out, and then this program is called again. Some commands would do
        // half of their work, although `.git` cannot be changed.
        Answer::Sandbox if is_elsewhere(&git, &words, std::env::var_os(FOLDER)) => {
            start(&git, &args, input, &[INSIDE])
        }
        Answer::Sandbox => {
            eprintln!("fatal: Operation not permitted. This has to run outside of the sandbox.");
            ExitCode::from(REFUSED)
        }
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
    Sandbox,
}

/// Where the service listens, the address of its interface, and the token.
fn service() -> Option<(SocketAddr, String, String)> {
    let (url, token) = (std::env::var(URL).ok()?, std::env::var(TOKEN).ok()?);
    let url = url.strip_suffix("/mcp")?;
    let host = url.strip_prefix("http://")?.split('/').next()?;
    Some((host.parse().ok()?, url.to_owned(), token))
}

/// Tells the service that the shell of the agent finds this program and not
/// the real `git`. Without that, the service would ask about each command.
/// Nothing depends on the answer, so a sandbox without network does no harm.
fn greet() {
    let Some((address, url, token)) = service() else {
        return;
    };
    let path = url.trim_start_matches("http://");
    let path = path.find('/').map_or("", |at| &path[at..]);
    let body = r#"{"args":["status"],"folder":".","input":"","editor":false}"#;
    let request = format!(
        "POST {path}/git-wishes HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let Ok(mut stream) = TcpStream::connect_timeout(&address, NEARBY) else {
        return;
    };
    let _ = stream.set_read_timeout(Some(GREETING));
    if stream.write_all(request.as_bytes()).is_ok() {
        let _ = stream.read(&mut [0; 16]);
    }
}

async fn ask(args: &[String], input: &[u8]) -> Answer {
    let missing = || Answer::No("OwO! Git Agent does not answer, so nothing was changed.".into());
    let Some((address, url, token)) = service() else {
        return missing();
    };
    // A sandbox without network refuses this in its own way.
    match TcpStream::connect_timeout(&address, Duration::from_secs(5)) {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::PermissionDenied => return Answer::Sandbox,
        Err(_) => return missing(),
    }
    let editor = ["GIT_EDITOR", "GIT_SEQUENCE_EDITOR"];
    let body = json!({
        "args": args,
        "folder": std::env::current_dir().unwrap_or_default(),
        "input": String::from_utf8_lossy(input),
        "editor": editor.iter().any(|name| std::env::var(name).is_ok_and(starts_something)),
    });
    let client = reqwest::Client::builder().timeout(TIMEOUT).no_proxy();
    let Ok(client) = client.build() else {
        return missing();
    };
    let request = client.post(format!("{url}/git-wishes"));
    let answer = request.bearer_auth(token).json(&body).send().await;
    let Ok(answer) = answer else {
        return missing();
    };
    let answer: Value = answer.json().await.unwrap_or_default();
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

/// Whether a command is about a repository that is not the project, such as one
/// for a test. Where there is none yet, nothing can be lost.
fn is_elsewhere(git: &Path, words: &[String], project: Option<OsString>) -> bool {
    let options = parts(words).map_or(&[][..], |parts| parts.options);
    let mut command = Command::new(git);
    command.args(places(options));
    let output = command.args(["rev-parse", "--absolute-git-dir"]).output();
    let (Some(project), Ok(output)) = (project, output) else {
        return false;
    };
    let storage = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    match storage.is_empty() {
        true => true,
        false => is_apart(Path::new(&project), Path::new(&storage)),
    }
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
    let meaning = meaning.unwrap_or_default();
    let meaning = meaning.trim();
    if meaning.is_empty() {
        return words;
    }
    let mut all = found.options.to_vec();
    if meaning.starts_with('!') {
        all.push(meaning.to_owned());
    } else {
        all.extend(meaning.split_whitespace().map(str::to_owned));
    }
    all.extend_from_slice(found.rest);
    all
}

/// Whether the command reads a message or a list from its input.
fn reads_input(words: &[String]) -> bool {
    let named = parts(words).map(|found| found.name);
    words.iter().any(|word| {
        matches!(
            word.as_str(),
            "-" | "-F-" | "--stdin" | "--file=-" | "--pathspec-from-file=-"
        )
    }) || named == Some("am")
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
    fn knows_when_a_command_reads_its_input() {
        let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
        assert!(reads_input(&words("commit -F -")) && reads_input(&words("update-ref --stdin")));
        assert!(!reads_input(&words("commit -m x")));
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
    fn only_other_repositories_are_changed_inside_of_a_sandbox() {
        let folder = tempfile::tempdir().unwrap();
        let [project, other, empty] = ["project", "other", "empty"].map(|name| {
            let place = folder.path().join(name);
            std::fs::create_dir(&place).unwrap();
            place
        });
        for place in [&project, &other] {
            let made = Command::new("git").args(["init", "-q"]).arg(place).status();
            assert!(made.unwrap().success());
        }
        let elsewhere = |place: &Path, project: Option<&Path>| {
            let words = ["-C", place.to_str().unwrap(), "clean", "-fd"].map(str::to_owned);
            is_elsewhere(Path::new("git"), &words, project.map(OsString::from))
        };
        assert!(elsewhere(&other, Some(&project)) && elsewhere(&empty, Some(&project)));
        assert!(!elsewhere(&project, Some(&project)));
        assert!(!elsewhere(&project.join(".git"), Some(&project)));
        // In doubt, somebody is asked.
        assert!(!elsewhere(&other, None) && !elsewhere(&other, Some(&empty)));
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
