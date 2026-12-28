//! Starts an agent with a clean environment.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::task::JoinHandle;

use super::Start;
use crate::error::{EngineError, Result};
use crate::hidden::hide;
use crate::tree::{Ending, Signal};
use crate::workspace::CodexHome;

/// Marks of a running agent. The service may have been started by one, and a
/// second one would take itself for a part of the first.
const MARKS: [&str; 8] = [
    "CLAUDECODE",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SIMPLE",
    "CLAUDE_PID",
];

/// There is no such thing, so Git gives up before it contacts anybody.
const NOWHERE: &str = "url.push-is-off://";
const MOST_ERROR_BYTES: usize = 8 * 1024;
/// A program it has started can keep the pipe open after the end.
const LAST_WORDS: Duration = Duration::from_secs(2);

/// A process that is spoken to in lines of JSON.
pub struct Talking {
    child: Option<Child>,
    route: Option<CodexHome>,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    errors: Errors,
}

/// What a process says about its problems. It is read all the time: a pipe that
/// nobody empties is full at some point, and then the process stands still.
struct Errors {
    /// Only the end, which says why it stopped.
    text: Arc<Mutex<Vec<u8>>>,
    reading: Option<JoinHandle<()>>,
}

impl Errors {
    fn of(pipe: Option<ChildStderr>) -> Self {
        let text = Arc::<Mutex<Vec<u8>>>::default();
        let kept = Arc::clone(&text);
        let reading = pipe.map(|mut pipe| {
            tokio::spawn(async move {
                let mut part = [0; 4096];
                while let Ok(count @ 1..) = pipe.read(&mut part).await {
                    let mut text = kept.lock().unwrap_or_else(PoisonError::into_inner);
                    text.extend_from_slice(&part[..count]);
                    let old = text.len().saturating_sub(MOST_ERROR_BYTES);
                    text.drain(..old);
                }
            })
        });
        Errors { text, reading }
    }

    async fn last(&mut self) -> String {
        if let Some(reading) = self.reading.take() {
            let _ = tokio::time::timeout(LAST_WORDS, reading).await;
        }
        let text = self.text.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&text).trim().to_owned()
    }
}

pub(super) fn unsupported(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    [
        "unknown configuration field",
        "unknown field",
        "unknown option",
        "unrecognized option",
        "unexpected argument",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
}

impl Talking {
    pub fn start(mut command: Command) -> Result<Self> {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => EngineError::code("agent_not_found"),
            _ => EngineError::new("agent_failed", error.to_string()),
        })?;
        let missing = || EngineError::new("agent_failed", "no connection to the process");
        let input = child.stdin.take().ok_or_else(missing)?;
        let output = child.stdout.take().ok_or_else(missing)?;
        Ok(Talking {
            input,
            output: BufReader::new(output).lines(),
            errors: Errors::of(child.stderr.take()),
            child: Some(child),
            route: None,
        })
    }

    pub(super) fn task(mut command: Command, route: Option<CodexHome>) -> Result<Self> {
        if let Some(home) = &route {
            home.apply(&mut command);
            #[cfg(unix)]
            command.process_group(0);
        }
        let mut talking = Self::start(command)?;
        talking.route = route;
        Ok(talking)
    }

    pub async fn send(&mut self, message: &serde_json::Value) -> Result<()> {
        let line = format!("{message}\n");
        self.input.write_all(line.as_bytes()).await?;
        Ok(self.input.flush().await?)
    }

    /// The next message. `None` means that the process has ended. What is not
    /// JSON is a notice for people and of no interest here.
    pub async fn next(&mut self) -> Option<serde_json::Value> {
        loop {
            let line = self.output.next_line().await.ok()??;
            // Never forward a diagnostic or an event echoing the relay word.
            if self
                .route
                .as_ref()
                .is_some_and(|home| home.contains_word(&line))
            {
                return None;
            }
            if let Ok(message) = serde_json::from_str(&line) {
                return Some(message);
            }
        }
    }

    /// Never skip a malformed event on a channel watched for tool use.
    pub(super) async fn checked(&mut self) -> Option<serde_json::Value> {
        let line = self.output.next_line().await.ok()??;
        serde_json::from_str(&line).ok()
    }

    /// Keep diagnostic text inside the process wrapper. A startup error
    /// may contain credentials, command arguments or a prompt.
    pub(super) async fn unknown_option(&mut self) -> bool {
        let diagnostic = tokio::time::timeout(Duration::from_millis(150), self.errors.last()).await;
        diagnostic.is_ok_and(|text| unsupported(&text))
    }

    /// Asks it and everything it has started to end, and does not wait. Only for
    /// a process that is alone in a group of its own.
    pub fn end_all(self) {
        self.end_with(Signal::End);
    }

    pub(super) fn end_with(mut self, signal: Signal) {
        self.end(signal);
    }

    fn end(&mut self, signal: Signal) {
        if let Some(child) = self.child.take()
            && let Some(id) = child.id()
        {
            // Windows finds the others only below the first one, for example
            // `node` below `npx.cmd`. So that one has to be there still, and may
            // not yet hear that its input has ended.
            let ending = Ending::ask(id, None, signal);
            ending.finish_alone(child);
        }
    }

    /// Why it ended, in its own words.
    pub async fn last_words(&mut self) -> String {
        // Keep the child id until the entire group has received the signal.
        if self.route.is_some() {
            return String::new();
        }
        let words = self.errors.last().await;
        if let Some(child) = &mut self.child {
            let _ = child.wait().await;
        }
        words
    }
}

impl Drop for Talking {
    fn drop(&mut self) {
        // Covers cancellation during initialization and while waiting for
        // user approval, even before a Session is returned to the caller.
        if self.route.is_some() {
            self.end(Signal::Kill);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_process_that_complains_a_lot_does_not_stand_still() {
        let mut command = Command::new("sh");
        // Far more than a pipe holds, before it says anything of interest.
        let script = "yes complaint | head -c 1000000 >&2; echo '{\"ready\":true}'; echo end >&2";
        command.args(["-c", script]);
        let mut process = Talking::start(command).unwrap();
        let limit = Duration::from_secs(20);
        let message = tokio::time::timeout(limit, process.next()).await.unwrap();
        assert_eq!(message.unwrap()["ready"], true);
        assert!(process.last_words().await.ends_with("end"));
    }
}

/// Whether the agent may push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pushing {
    Allowed,
    /// Allowed, but Git pushes neither submodules nor tags along that nobody
    /// asked for: the preview does not show them. The value is that of
    /// `push.recurseSubmodules`.
    Alone(&'static str),
    /// Git refuses it, for every way to call it. Fetching still works. An agent
    /// that removes the variables on purpose is not stopped.
    Refused {
        /// Addresses of the remotes, exactly as they are in the settings.
        remotes: Vec<String>,
        /// Addresses that are only used for pushing.
        push_only: Vec<String>,
    },
}

pub fn command(program: &Path, folder: &Path, pushing: &Pushing) -> Command {
    let mut command = Command::new(program);
    hide(command.as_std_mut());
    command.current_dir(folder);
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    for name in MARKS {
        command.env_remove(name);
    }
    let mut rules: Vec<(String, &str)> = Vec::new();
    match pushing {
        Pushing::Allowed => {}
        Pushing::Alone(submodules) => {
            rules.push(("push.recurseSubmodules".to_owned(), submodules));
            rules.push(("push.followTags".to_owned(), "false"));
        }
        Pushing::Refused { remotes, push_only } => {
            // The longest address wins. So the whole ones come first, or a rule
            // in the settings of the user could be longer. The empty one is for
            // all other addresses. Git ignores these rules where an address is
            // only for pushing, but not the ones that count for everything.
            let rule = |name: &str| format!("{NOWHERE}.{name}");
            let for_pushing = remotes.iter().map(|url| (rule("pushInsteadOf"), url));
            let for_all = push_only.iter().map(|url| (rule("insteadOf"), url));
            let all = for_pushing.chain(for_all);
            rules.extend(all.map(|(name, url)| (name, url.as_str())));
            rules.push((rule("pushInsteadOf"), ""));
        }
    }
    add_settings(&mut command, &rules);
    command
}

/// Settings for every `git` that the program starts. They count more than those
/// in files, and come after the ones that are there already.
fn add_settings(command: &mut Command, settings: &[(String, &str)]) {
    if settings.is_empty() {
        return;
    }
    let before = std::env::var("GIT_CONFIG_COUNT").ok();
    let before: usize = before.and_then(|count| count.parse().ok()).unwrap_or(0);
    for (index, (name, value)) in settings.iter().enumerate() {
        let index = before + index;
        command.env(format!("GIT_CONFIG_KEY_{index}"), name);
        command.env(format!("GIT_CONFIG_VALUE_{index}"), value);
    }
    command.env("GIT_CONFIG_COUNT", (before + settings.len()).to_string());
}

/// Put only the turn's executables on PATH. Do not pass credentials
/// to project commands in environment variables.
pub fn guard(command: &mut Command, start: &Start) {
    command
        .env_remove("OWO_GIT_AGENT_TASK_TOKEN")
        .env_remove("OWO_GIT_AGENT_TASK_APPROVAL");
    // The reserve is checked at turn boundaries even without Git previews.
    command.env(crate::hold::TASK_TURN, "1");
    let Some(folder) = &start.guard else {
        return;
    };
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let all = std::iter::once(folder.clone()).chain(std::env::split_paths(&paths));
    if let Ok(paths) = std::env::join_paths(all) {
        command.env("PATH", paths);
        command.env("OWO_GIT_AGENT_TASK_URL", &start.tools.url);
    }
}

/// Finds a command line tool. A service started from the menu of the system
/// may not have the user's own folder in its `PATH`.
pub fn locate(name: &str, variable: &str) -> PathBuf {
    if let Some(program) = std::env::var_os(variable) {
        return PathBuf::from(program);
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let own = directories::BaseDirs::new().map(|folders| folders.home_dir().join(".local/bin"));
    std::env::split_paths(&paths)
        .chain(own)
        .find_map(|folder| locate_in(&folder, name))
        .unwrap_or_else(|| PathBuf::from(name))
}

/// On Windows, `npx` is a batch file.
pub fn locate_in(folder: &Path, name: &str) -> Option<PathBuf> {
    let names: &[String] = &if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd")]
    } else {
        vec![name.to_owned()]
    };
    let mut programs = names.iter().map(|name| folder.join(name));
    programs.find(|program| program.is_file())
}

/// Whether `locate` finds it anywhere.
pub fn is_installed(name: &str) -> bool {
    locate(name, "") != Path::new(name)
}
