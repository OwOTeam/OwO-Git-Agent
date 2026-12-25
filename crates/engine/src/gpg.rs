//! Runs GnuPG: lists, creates and exports signing keys.
//!
//! Secret keys and their passphrases never pass through this program. GnuPG
//! keeps the keys and asks for passphrases in a window of its own.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use owo_git_domain::signing_key::{SigningKey, parse_secret_keys};
use tokio::process::Command;

use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::hidden::hide;

const TIMEOUT: Duration = Duration::from_secs(30);
/// The user has to think of a passphrase meanwhile.
const CREATE_TIMEOUT: Duration = Duration::from_secs(300);
/// Long enough to be useful, short enough to limit the harm of a lost key.
const LIFETIME: &str = "2y";

pub struct Gpg {
    program: String,
}

impl Gpg {
    /// The program that Git uses in this repository.
    pub async fn of(git: &Git) -> Result<Self> {
        let mut program = "gpg".to_owned();
        for name in ["gpg.openpgp.program", "gpg.program"] {
            if let Some(configured) = git.config(name).await? {
                program = configured;
                break;
            }
        }
        // Git for Windows brings GnuPG along, in a folder only it knows of. If
        // there is another one, its keys are not the ones that Git signs with.
        if cfg!(windows)
            && let Some(found) = git.finds_program(&program).await
        {
            program = found;
        }
        Ok(Gpg { program })
    }

    pub async fn version(&self) -> Result<String> {
        let text = self.text(&["--version"], TIMEOUT).await?;
        let first = text.lines().next().unwrap_or_default();
        Ok(first.rsplit(' ').next().unwrap_or_default().to_owned())
    }

    pub async fn keys(&self) -> Result<Vec<SigningKey>> {
        let args = ["--list-secret-keys", "--with-colons", "--fixed-list-mode"];
        Ok(parse_secret_keys(&self.text(&args, TIMEOUT).await?))
    }

    pub async fn key(&self, fingerprint: &str) -> Result<SigningKey> {
        let keys = self.keys().await?;
        keys.into_iter()
            .find(|key| key.fingerprint == fingerprint)
            .ok_or_else(|| EngineError::new("unknown_key", fingerprint))
    }

    /// The public part as text, ready for GitHub.
    pub async fn public_key(&self, fingerprint: &str) -> Result<String> {
        let key = self.key(fingerprint).await?;
        self.text(&["--armor", "--export", "--", &key.fingerprint], TIMEOUT)
            .await
    }

    /// Creates a key that can only sign, and returns its fingerprint.
    pub async fn create(&self, name: &str, email: &str, passphrase: bool) -> Result<String> {
        let (name, email) = (name.trim(), email.trim());
        let bad = |text: &str| {
            text.is_empty() || text.contains(['<', '>']) || text.chars().any(char::is_control)
        };
        if bad(name) || bad(email) || !email.contains('@') {
            return Err(EngineError::code("bad_request"));
        }
        let user = format!("{name} <{email}>");
        let mut args = vec!["--status-fd", "1"];
        if !passphrase {
            args.extend(["--pinentry-mode", "loopback", "--passphrase", ""]);
        }
        args.extend([
            "--quick-generate-key",
            "--",
            &user,
            "ed25519",
            "sign",
            LIFETIME,
        ]);
        let text = self.text(&args, CREATE_TIMEOUT).await?;
        // MATCHED: status words of GnuPG.
        text.lines()
            .find_map(|line| line.strip_prefix("[GNUPG:] KEY_CREATED "))
            .and_then(|rest| rest.split(' ').nth(1))
            .map(str::to_owned)
            .ok_or_else(|| EngineError::new("gpg_failed", text))
    }

    async fn text(&self, args: &[&str], limit: Duration) -> Result<String> {
        let output = self.run(args, limit).await?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        let text = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        // MATCHED: the user closed the passphrase window.
        let code = if text.contains("cancelled") || text.contains("canceled") {
            "cancelled"
        } else {
            "gpg_failed"
        };
        Err(EngineError::new(code, text))
    }

    async fn run(&self, args: &[&str], limit: Duration) -> Result<Output> {
        let mut command = Command::new(&self.program);
        command
            .args(["--batch", "--no-tty"])
            .args(args)
            // Error texts are matched, so they have to be English.
            .env("LC_ALL", "C.UTF-8")
            .env("LANGUAGE", "")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(path) = with_own_folder(&self.program, std::env::var_os("PATH")) {
            command.env("PATH", path);
        }
        hide(command.as_std_mut());
        match tokio::time::timeout(limit, command.output()).await {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(EngineError::new("gpg_not_found", error.to_string()))
            }
            Ok(Err(error)) => Err(error.into()),
            Err(_) => Err(EngineError::new("gpg_failed", "timeout")),
        }
    }
}

/// Git for Windows keeps the helpers of GnuPG in one folder and the libraries
/// they need in another, next to `gpg` itself. Git knows that, Windows does not:
/// without it, nobody who has no keys yet can create one.
fn with_own_folder(program: &str, path: Option<OsString>) -> Option<OsString> {
    let folder = Path::new(program).parent()?;
    if !cfg!(windows) || !folder.is_absolute() {
        return None;
    }
    let others = path.unwrap_or_default();
    let all = std::iter::once(folder.to_path_buf()).chain(std::env::split_paths(&others));
    std::env::join_paths(all).ok()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn finds_the_libraries_next_to_the_program() {
        let path = |program: &str| with_own_folder(program, Some(r"C:\one;C:\two".into()));
        let wanted = r"C:\Git\usr\bin;C:\one;C:\two";
        assert_eq!(path(r"C:\Git\usr\bin\gpg.exe"), Some(wanted.into()));
        assert_eq!(path("gpg"), None);
    }
}
