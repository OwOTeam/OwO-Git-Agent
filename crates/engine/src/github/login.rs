//! Signs in through `gh`, the command line tool of GitHub.
//!
//! It is an application GitHub already knows, and it keeps the token in the
//! keyring. So this program needs neither a registration nor a password.

use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use crate::error::{EngineError, Result};

const HOST: &str = "github.com";
/// The only permission that is asked for on top of the usual ones.
const PERMISSION: &str = "write:gpg_key";
const PAGE: &str = "https://github.com/login/device";
const CODE_TIMEOUT: Duration = Duration::from_secs(30);

/// Typed in by the user on the page of GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LoginCode {
    pub code: String,
    pub url: &'static str,
}

#[derive(Debug, Clone)]
pub struct Gh {
    program: String,
}

impl Gh {
    pub fn new(program: impl Into<String>) -> Self {
        Gh {
            program: program.into(),
        }
    }

    pub async fn installed(&self) -> bool {
        let output = self.command(&["--version"]).output().await;
        output.is_ok_and(|output| output.status.success())
    }

    pub async fn token(&self) -> Option<String> {
        let args = ["auth", "token", "--hostname", HOST];
        let output = self.command(&args).output().await.ok()?;
        let token = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        (output.status.success() && !token.is_empty()).then_some(token)
    }

    /// Starts to sign in, or to add the missing permission. The process waits
    /// for the user and ends when they are done.
    pub async fn start_login(&self) -> Result<(LoginCode, Child)> {
        let known = self.token().await.is_some();
        let mut args = vec!["auth", if known { "refresh" } else { "login" }];
        args.extend(["--hostname", HOST, "--scopes", PERMISSION]);
        if !known {
            args.extend(["--web", "--git-protocol", "https"]);
        }
        let mut child = self
            .command(&args)
            .spawn()
            .map_err(|error| EngineError::new("gh_not_found", error.to_string()))?;
        let Some(stderr) = child.stderr.take() else {
            return Err(EngineError::code("github_login_failed"));
        };
        let mut lines = BufReader::new(stderr).lines();
        let mut said = Vec::new();
        let code = tokio::time::timeout(CODE_TIMEOUT, async {
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(code) = find_code(&line) {
                    return Some(code);
                }
                said.push(line);
            }
            None
        })
        .await;
        let Ok(Some(code)) = code else {
            return Err(EngineError::new("github_login_failed", said.join("\n")));
        };
        // Keep reading: a full pipe would stop the process.
        tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        Ok((LoginCode { code, url: PAGE }, child))
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .env("GH_PROMPT_DISABLED", "1")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
    }
}

/// MATCHED: `! First copy your one-time code: ABCD-1234`.
fn find_code(line: &str) -> Option<String> {
    let (_, code) = line.split_once("one-time code: ")?;
    let code = code.trim();
    let valid = code.len() == 9
        && code.bytes().enumerate().all(|(index, byte)| match index {
            4 => byte == b'-',
            _ => byte.is_ascii_alphanumeric(),
        });
    valid.then(|| code.to_owned())
}

#[cfg(test)]
mod tests {
    use super::find_code;

    #[test]
    fn finds_the_code() {
        let line = "! First copy your one-time code: AB12-CD34";
        assert_eq!(find_code(line).as_deref(), Some("AB12-CD34"));
        assert_eq!(find_code("one-time code: <script>"), None);
        assert_eq!(find_code("Open this URL to continue"), None);
    }
}
