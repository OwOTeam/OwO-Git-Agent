//! Messages to a program this service starts: one line each.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

use super::{Extra, Wire};
use crate::agents::{Pushing, Talking, command, locate};
use crate::error::{EngineError, Result};

type Waiting = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

pub struct Pipe {
    /// The process ends when this is dropped.
    lines: mpsc::Sender<Value>,
    waiting: Waiting,
}

impl Pipe {
    /// `stranger` for a program that came from the directory. This does not lock
    /// it in: it can still read the files of the user. But it does not get keys
    /// that are only in the environment.
    pub fn start(words: &[String], variables: &[(String, String)], stranger: bool) -> Result<Self> {
        let (name, rest) = words
            .split_first()
            .ok_or_else(|| EngineError::code("mcp_bad_address"))?;
        // In the folder of the user, like a program from the menu.
        let folder = directories::BaseDirs::new().map(|folders| folders.home_dir().to_owned());
        let folder = folder.unwrap_or_else(|| PathBuf::from("."));
        let mut command = command(&locate(name, ""), &folder, &Pushing::Allowed);
        if stranger {
            command.env_clear();
            command.envs(std::env::vars_os().filter(|(name, _)| is_needed(name)));
            // `npx` starts the real server as another process. In a group of
            // their own, all of them are found and ended.
            #[cfg(unix)]
            command.process_group(0);
        }
        command.args(rest);
        for (name, value) in variables {
            command.env(name, value);
        }
        let process = Talking::start(command).map_err(|error| {
            let code = match error.code {
                "agent_not_found" => "mcp_program_missing",
                _ => "mcp_unreachable",
            };
            EngineError::new(code, name.clone())
        })?;
        let mut process = Ended(Some(process), stranger);
        let (lines, mut orders) = mpsc::channel::<Value>(16);
        let waiting = Waiting::default();
        let answers = Arc::clone(&waiting);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    order = orders.recv() => {
                        let Some(order) = order else { break };
                        if process.send(&order).await.is_err() {
                            break;
                        }
                    }
                    message = process.next() => {
                        let Some(message) = message else { break };
                        if let Some(reply) = pass_on(message, &answers)
                            && process.send(&reply).await.is_err()
                        {
                            break;
                        }
                    }
                }
            }
            // Whoever still waits hears that nobody answers any more.
            lock(&answers).clear();
        });
        Ok(Pipe { lines, waiting })
    }
}

/// Ends a process of a stranger with everything it has started, no matter how
/// the task that speaks to it ends. Any other one is only ended itself.
struct Ended(Option<Talking>, bool);

impl Ended {
    async fn send(&mut self, message: &Value) -> Result<()> {
        match &mut self.0 {
            Some(process) => process.send(message).await,
            None => Err(EngineError::code("mcp_unreachable")),
        }
    }

    async fn next(&mut self) -> Option<Value> {
        self.0.as_mut()?.next().await
    }
}

impl Drop for Ended {
    fn drop(&mut self) {
        if let (Some(process), true) = (self.0.take(), self.1) {
            process.end_all();
        }
    }
}

/// What programs need to find their files, their language, a proxy and, for
/// Docker, the service behind it.
fn is_needed(name: &OsStr) -> bool {
    #[rustfmt::skip]
    const NEEDED: [&str; 39] = [
        "PATH", "HOME", "USER", "LOGNAME", "SHELL", "LANG", "LANGUAGE", "TZ", "TMPDIR", "TEMP", "TMP",
        "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY", "SSL_CERT_FILE", "SSL_CERT_DIR",
        "NODE_EXTRA_CA_CERTS", "XDG_RUNTIME_DIR", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME",
        "DOCKER_HOST", "DOCKER_CONTEXT", "DOCKER_CONFIG",
        // Windows
        "PATHEXT", "SYSTEMROOT", "SYSTEMDRIVE", "WINDIR", "COMSPEC", "USERPROFILE", "USERNAME", "HOMEDRIVE",
        "HOMEPATH", "APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "PROGRAMFILES", "PROCESSOR_ARCHITECTURE",
    ];
    // Proxies are often written small, and Windows does not care.
    let name = name.to_string_lossy().to_ascii_uppercase();
    NEEDED.contains(&name.as_str()) || name.starts_with("LC_")
}

/// Gives an answer to whoever waits for it. Older servers also ask something
/// themselves; the return value is what to say to that.
fn pass_on(message: Value, waiting: &Waiting) -> Option<Value> {
    let asks = message.get("method").is_some();
    if !asks {
        let sender = lock(waiting).remove(&message["id"].as_u64()?);
        if let Some(sender) = sender {
            let _ = sender.send(message);
        }
        return None;
    }
    let id = message.get("id")?;
    Some(if message["method"] == "ping" {
        json!({ "jsonrpc": "2.0", "id": id, "result": {} })
    } else {
        let error = json!({ "code": -32601, "message": "Not possible here" });
        json!({ "jsonrpc": "2.0", "id": id, "error": error })
    })
}

fn lock(waiting: &Waiting) -> std::sync::MutexGuard<'_, HashMap<u64, oneshot::Sender<Value>>> {
    waiting.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Takes the entry back if nobody waits any more.
struct Entry<'a>(&'a Waiting, u64);

impl Drop for Entry<'_> {
    fn drop(&mut self) {
        lock(self.0).remove(&self.1);
    }
}

#[async_trait]
impl Wire for Pipe {
    async fn send(&self, message: Value, _: Extra) -> Result<Value> {
        let id = message["id"].as_u64().unwrap_or_default();
        let gone = || EngineError::new("mcp_unreachable", "The program has ended.");
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting).insert(id, sender);
        let _entry = Entry(&self.waiting, id);
        self.lines.send(message).await.map_err(|_| gone())?;
        answer.await.map_err(|_| gone())
    }

    async fn notify(&self, message: Value, _: Extra) -> Result<()> {
        let sent = self.lines.send(message).await;
        sent.map_err(|_| EngineError::new("mcp_unreachable", "The program has ended."))
    }
}
