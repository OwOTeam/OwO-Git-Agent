//! Reads the account tier with ACP, without prompting the agent.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::visits::tidy;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::time::{Instant, timeout_at};

use crate::agents::process::{Pushing, command};
use crate::tree::{Ending, Signal};
use crate::true_path::true_path;

const TIMEOUT: Duration = Duration::from_secs(20);
const CLOSE: Duration = Duration::from_secs(1);
const MOST_BYTES_PER_LINE: u64 = 256 * 1024;

pub(crate) struct SessionTier {
    pub session_id: String,
    pub name: Option<String>,
}

pub(crate) async fn read(
    program: &Path,
    folder: &Path,
    previous: Option<&str>,
) -> Option<SessionTier> {
    let until = Instant::now() + TIMEOUT;
    std::fs::create_dir_all(folder).ok()?;
    let folder = true_path(folder).ok()?;
    let cwd = folder.to_str()?;
    let mut acp = Acp::start(program, &folder)?;
    let tier = timeout_at(until - CLOSE, acp.open(cwd, previous))
        .await
        .ok()??;
    // Whether or not it answers: the program is ended right after this.
    let close = acp.request("session/close", json!({ "sessionId": tier.session_id }));
    let _ = timeout_at(until, close).await;
    Some(tier)
}

/// One child and its pipes. Drop handles timeouts and cancellation as well as
/// the normal end of the session. On Windows the root must still be around
/// when taskkill looks for its children.
struct Acp {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next_id: u64,
}

impl Acp {
    fn start(program: &Path, folder: &Path) -> Option<Self> {
        let mut command = command(program, folder, &Pushing::Allowed);
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command
            .arg("acp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .ok()?;
        Some(Self {
            input: child.stdin.take()?,
            output: BufReader::new(child.stdout.take()?),
            child,
            next_id: 0,
        })
    }

    async fn open(&mut self, cwd: &str, previous: Option<&str>) -> Option<SessionTier> {
        let params = json!({ "protocolVersion": 1, "clientCapabilities": {} });
        let reply = self.request("initialize", params).await?;
        if reply["result"]["agentCapabilities"]["_meta"]["antigravity"]["tier"].as_bool()
            != Some(true)
        {
            return None;
        }
        if let Some(session_id) = previous {
            let params = json!({ "sessionId": session_id, "cwd": cwd, "mcpServers": [] });
            let reply = self.request("session/resume", params).await?;
            if reply["result"].is_object() {
                return Some(session_tier(reply, session_id.to_owned()));
            }
            // Only a rejection of resume warrants creating another session.
            let error = &reply["error"];
            if !error["code"].is_i64() || !error["message"].is_string() {
                return None;
            }
        }
        let params = json!({ "cwd": cwd, "mcpServers": [] });
        let reply = self.request("session/new", params).await?;
        let session_id = reply["result"]["sessionId"].as_str()?.to_owned();
        if session_id.is_empty() {
            return None;
        }
        Some(session_tier(reply, session_id))
    }

    async fn request(&mut self, method: &str, params: Value) -> Option<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.input
            .write_all(format!("{message}\n").as_bytes())
            .await
            .ok()?;
        self.input.flush().await.ok()?;
        let mut line = Vec::new();
        loop {
            line.clear();
            (&mut self.output)
                .take(MOST_BYTES_PER_LINE)
                .read_until(b'\n', &mut line)
                .await
                .ok()?;
            if line.last() != Some(&b'\n') {
                return None;
            }
            let reply: Value = serde_json::from_slice(&line).ok()?;
            if reply["jsonrpc"] == "2.0" && reply["id"].as_u64() == Some(id) {
                return Some(reply);
            }
        }
    }
}

impl Drop for Acp {
    fn drop(&mut self) {
        if let Some(id) = self.child.id() {
            Ending::ask(id, None, Signal::Kill);
        }
    }
}

fn session_tier(reply: Value, session_id: String) -> SessionTier {
    let name = reply["result"]["_meta"]["antigravity"]["tier"]["name"]
        .as_str()
        .and_then(tidy);
    SessionTier { session_id, name }
}
