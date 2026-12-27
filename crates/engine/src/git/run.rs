//! Starts `git` with a predictable environment.

use std::io::Write;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};

use owo_git_domain::failure::{classify, refused_by_github};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};

use super::Git;
use super::live::{alone, listen};
use crate::error::{EngineError, Result};
use crate::hidden::hide;

/// For what stays on this computer, the whole time. With a remote, the time
/// without any sign of life: a large history over a slow line can take hours.
const TIMEOUT: Duration = Duration::from_secs(600);
/// Nobody waits for these, and the next try comes soon. The whole time.
pub(super) const BACKGROUND_TIMEOUT: Duration = Duration::from_secs(120);

const LFS_TELLS: &str = "GIT_LFS_FORCE_PROGRESS";

/// How a command may talk to a remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Network {
    None,
    /// Started by a click: credential helpers may open a window.
    Foreground,
    /// Started by the timer: must never ask for anything.
    Background,
}

impl Git {
    /// Runs a command and returns its output, or an error if it failed.
    pub(super) async fn run(&self, args: &[&str]) -> Result<Vec<u8>> {
        let output = self.execute(args, None, &[], Network::None).await?;
        success(output)
    }

    /// Like `run`, for output that is a single line.
    pub(super) async fn line(&self, args: &[&str]) -> Result<String> {
        let output = self.run(args).await?;
        Ok(String::from_utf8_lossy(&output).trim().to_owned())
    }

    pub(super) async fn run_with_input(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
        let output = self.execute(args, Some(input), &[], Network::None).await?;
        success(output)
    }

    pub(super) async fn run_network(&self, args: &[&str], network: Network) -> Result<Vec<u8>> {
        success(self.execute(args, None, &[], network).await?)
    }

    /// Reads the output piece by piece, because it may not fit into the memory.
    pub(super) async fn stream(
        &self,
        args: &[&str],
        input: Option<&[u8]>,
        target: &mut (impl Write + Send),
    ) -> Result<()> {
        let mut command = self.command(args);
        command.stderr(Stdio::null());
        let mut child = start(&mut command, input)?;
        let work = async {
            if let Some(mut output) = child.stdout.take() {
                pour(&mut output, target).await?;
            }
            child.wait().await
        };
        let name = args.first().copied().unwrap_or_default();
        let ended = tokio::time::timeout(TIMEOUT, work).await;
        let status = ended.map_err(|_| EngineError::new("git_timeout", name))??;
        if !status.success() {
            return Err(EngineError::new(classify(""), name));
        }
        Ok(())
    }

    /// Returns the raw output: for commands where a non-zero exit is an answer.
    pub(super) async fn execute(
        &self,
        args: &[&str],
        input: Option<&[u8]>,
        env: &[(&str, &str)],
        network: Network,
    ) -> Result<Output> {
        if let Some(transfer) = &self.transfer {
            transfer.go_on()?;
        }
        let mut command = self.command(args);
        command.envs(env.iter().copied());
        let limit = match network {
            Network::Background => BACKGROUND_TIMEOUT,
            _ => TIMEOUT,
        };
        if network != Network::None {
            self.prepare_network(&mut command, network).await;
            alone(&mut command);
            if let Some(transfer) = &self.transfer {
                transfer.connects();
            }
        }
        let child = start(&mut command, input)?;
        let started = Instant::now();
        // Only the name of the command: arguments can contain messages.
        let name = name_of(args);
        let result = if network == Network::None {
            match tokio::time::timeout(limit, child.wait_with_output()).await {
                Ok(output) => output.map_err(EngineError::from),
                Err(_) => Err(EngineError::code("git_timeout")),
            }
        } else {
            let limit = self.patience.unwrap_or(limit);
            let heard = listen(child, limit, self.transfer.as_deref());
            match network {
                // Given up, it ends with everything it has started.
                Network::Background => tokio::time::timeout(limit, heard)
                    .await
                    .unwrap_or_else(|_| Err(EngineError::code("git_timeout"))),
                _ => heard.await,
            }
        };
        let milliseconds = started.elapsed().as_millis() as u64;
        let exit = result.as_ref().ok().and_then(|output| output.status.code());
        if network == Network::None {
            tracing::debug!(command = name, milliseconds, exit, "git");
        } else {
            tracing::info!(command = name, milliseconds, exit, "git remote");
        }
        result.map_err(|error| match error.code {
            "git_timeout" => EngineError::new(error.code, name),
            _ => error,
        })
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = base_command(Some(&self.path));
        // With this setting of the user, Git would also push submodules, move
        // them to other commits and throw away changes in them, and no preview
        // says so. The program asks about them by itself. Fetching only brings
        // something, so it stays as the user wants it.
        if name_of(args) != "fetch" {
            command.args(["-c", "submodule.recurse=false"]);
        }
        command.args(args);
        // File names follow `--`. A file called `*.rs` or `:x` is that file and
        // not a pattern. This must not be set for every command: `git stash`
        // uses patterns itself and would leave untracked files behind.
        if args.contains(&"--") {
            command.env("GIT_LITERAL_PATHSPECS", "1");
        }
        if let Some(index) = &self.index {
            command.env("GIT_INDEX_FILE", index);
        }
        if self.history {
            command
                .env("GIT_DIR", &self.path)
                .env("GIT_WORK_TREE", &self.path);
        }
        if self.cut_off {
            command
                .env("GIT_ALLOW_PROTOCOL", "none")
                .env("GIT_NO_LAZY_FETCH", "1")
                .env("GIT_LFS_SKIP_SMUDGE", "1");
        }
        command
    }

    /// SSH must not wait for a password on a terminal nobody looks at. A
    /// command the user configured is left alone.
    async fn prepare_network(&self, command: &mut Command, network: Network) {
        let configured = std::env::var_os("GIT_SSH_COMMAND").is_some()
            || std::env::var_os("GIT_SSH").is_some()
            || base_command(Some(&self.path))
                .args(["config", "core.sshCommand"])
                .output()
                .await
                .is_ok_and(|output| output.status.success());
        if !configured {
            command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
        }
        // Without a terminal, Git LFS says nothing until a file is there. That
        // can take longer than anybody waits for a sign of life.
        if std::env::var_os(LFS_TELLS).is_none() {
            command.env(LFS_TELLS, "1");
        }
        if network == Network::Background {
            command.env("GCM_INTERACTIVE", "never");
            command.env("GIT_ASKPASS", "true");
            command.env("SSH_ASKPASS_REQUIRE", "never");
        }
    }
}

/// The command itself, behind the settings in front of it.
fn name_of<'a>(args: &[&'a str]) -> &'a str {
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if word != "-c" {
            return word;
        }
        words.next();
    }
    ""
}

fn start(command: &mut Command, input: Option<&[u8]>) -> Result<Child> {
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command
        .spawn()
        .map_err(|error| spawn_error(command, error))?;
    // Write from a separate task: Git may start to answer before it has read
    // everything, and both sides would wait for each other.
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        let input = input.to_vec();
        tokio::spawn(async move {
            let _ = stdin.write_all(&input).await;
        });
    }
    Ok(child)
}

pub(super) async fn pour(
    source: &mut (impl AsyncRead + Unpin),
    target: &mut (impl Write + Send),
) -> std::io::Result<()> {
    let mut piece = vec![0; 256 * 1024];
    loop {
        let count = source.read(&mut piece).await?;
        if count == 0 {
            return Ok(());
        }
        target.write_all(&piece[..count])?;
    }
}

/// Settings that every call shares.
pub(super) fn base_command(path: Option<&Path>) -> Command {
    let mut command = Command::new("git");
    if let Some(path) = path {
        command.current_dir(path);
    }
    // The service may itself have been started from a Git hook.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    command
        // Error texts are matched, so they have to be English.
        .env("LC_ALL", "C.UTF-8")
        .env("LANGUAGE", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        // No editor: messages come from the interface or stay as they are.
        .env("GIT_EDITOR", "true")
        .env("GIT_SEQUENCE_EDITOR", "true")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .env("GIT_PAGER", "cat")
        // Before a commit from here, the user was asked already.
        .env(super::hook::CHECKED, "1")
        // Reading the status must not get in the way of a command elsewhere.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(["-c", "core.quotepath=false", "-c", "color.ui=false"])
        // Another setting would show the changes inside of submodules, too, in
        // a form that nothing here can read.
        .args(["-c", "diff.submodule=short"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // When a request is cancelled, the process goes with it.
        .kill_on_drop(true);
    hide(command.as_std_mut());
    command
}

/// What a short name stands for that the user has defined. `places` are options
/// that say where. Waits, because the program of a hook has no runtime, but only
/// up to `until`. `None` if there is no answer, too.
pub(crate) fn short_name(
    folder: &Path,
    places: &[&str],
    name: &str,
    until: Instant,
) -> Option<String> {
    if Instant::now() >= until {
        return None;
    }
    let mut command = base_command(Some(folder));
    let command = command.as_std_mut();
    let name = format!("alias.{name}");
    let command = command.args(places).args(["config", "--get", &name]);
    let mut child = command.spawn().ok()?;
    // What it says fits into the pipe, or it would not end.
    while child.try_wait().ok()?.is_none() {
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut meaning = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut meaning).ok()?;
    let meaning = meaning.trim();
    (!meaning.is_empty()).then(|| meaning.to_owned())
}

/// Version of the installed Git, such as `2.56.1`.
pub async fn git_version() -> Result<String> {
    let mut command = base_command(None);
    let output = command.arg("--version").output().await;
    let output = output.map_err(|error| spawn_error(&command, error))?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(text
        .split_whitespace()
        .nth(2)
        .unwrap_or_default()
        .to_owned())
}

pub(super) fn success(output: Output) -> Result<Vec<u8>> {
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(failure(&output))
}

/// Git writes some failures, such as "nothing to commit", to standard output.
pub(super) fn failure(output: &Output) -> EngineError {
    let mut text = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if text.is_empty() {
        text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    }
    match refused_by_github(&text) {
        Some(refusal) => EngineError::new(refusal.code, refusal.words),
        None => EngineError::new(classify(&text), text),
    }
}

/// A missing program and a missing folder can look the same. Windows says that
/// a folder that is not there is no folder.
fn spawn_error(command: &Command, error: std::io::Error) -> EngineError {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    let folder = command.as_std().get_current_dir();
    match error.kind() {
        NotFound | NotADirectory if folder.is_some_and(|folder| !folder.is_dir()) => {
            let folder = folder.unwrap_or(Path::new("")).display();
            EngineError::new("folder_missing", folder.to_string())
        }
        NotFound => EngineError::new("git_not_found", error.to_string()),
        _ => error.into(),
    }
}
