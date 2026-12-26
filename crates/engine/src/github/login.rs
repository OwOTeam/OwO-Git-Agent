//! Signs in through `gh`, the command line tool of GitHub.
//!
//! It is an application GitHub already knows, and it keeps the token in the
//! keyring. So this program needs neither a registration nor a password.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use crate::error::{EngineError, Result};
use crate::hidden::hide;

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
    /// Where it is if it is not on the `PATH`.
    places: Vec<PathBuf>,
}

impl Gh {
    pub fn new(program: impl Into<String>) -> Self {
        Gh {
            program: program.into(),
            places: Vec::new(),
        }
    }

    /// The one of this computer, also if it was installed a moment ago.
    pub fn of_this_computer() -> Self {
        Gh {
            places: usual_places(std::env::consts::OS, |name| std::env::var_os(name)),
            ..Gh::new("gh")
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

    /// Ends the sign-in of `gh` on this computer, also for everybody else who
    /// uses it. GitHub itself keeps the permission until it is taken back there.
    pub async fn logout(&self, account: Option<&str>) -> Result<()> {
        let plain = ["auth", "logout", "--hostname", HOST];
        let mut named = plain.to_vec();
        named.extend(account.iter().flat_map(|account| ["--user", account]));
        let mut said = self.say(&named).await?;
        // Before version 2.40 there was only one account, and no such option.
        if account.is_some() && said.as_ref().is_some_and(|it| it.contains("unknown flag")) {
            said = self.say(&plain).await?;
        }
        said.map_or(Ok(()), |detail| {
            Err(EngineError::new("github_logout_failed", detail))
        })
    }

    /// `None` if it worked, otherwise what it said about it.
    async fn say(&self, args: &[&str]) -> Result<Option<String>> {
        let output = self
            .command(args)
            .output()
            .await
            .map_err(|error| EngineError::new("gh_not_found", error.to_string()))?;
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Ok((!output.status.success()).then_some(said))
    }

    fn command(&self, args: &[&str]) -> Command {
        let paths = std::env::var_os("PATH").unwrap_or_default();
        let mut command = Command::new(locate(&self.program, &paths, &self.places));
        command
            .args(args)
            .env("GH_PROMPT_DISABLED", "1")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        hide(command.as_std_mut());
        command
    }
}

/// Where the usual installers put `gh`: its own one and winget on Windows,
/// Homebrew on a Mac.
fn usual_places(system: &str, variable: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let below = |name: &str, parts: [&str; 2]| {
        let folder = variable(name).filter(|folder| !folder.is_empty())?;
        Some(
            parts
                .iter()
                .fold(PathBuf::from(folder), |path, part| path.join(part)),
        )
    };
    match system {
        "windows" => [
            below("ProgramFiles", ["GitHub CLI", "gh.exe"]),
            below("LOCALAPPDATA", ["Microsoft/WinGet/Links", "gh.exe"]),
        ]
        .into_iter()
        .flatten()
        .collect(),
        "macos" => ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"]
            .map(PathBuf::from)
            .to_vec(),
        _ => Vec::new(),
    }
}

/// A program that is running does not learn of a new `PATH`, and one that was
/// started from the Dock has a short one. The `PATH` comes first all the same:
/// the user may have put another `gh` there.
fn locate(program: &str, paths: &OsStr, places: &[PathBuf]) -> PathBuf {
    let file = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    let known = std::env::split_paths(paths).any(|folder| folder.join(&file).is_file());
    let place = places.iter().find(|place| !known && place.is_file());
    place
        .map_or_else(|| Path::new(program), PathBuf::as_path)
        .to_owned()
}

/// By its form, not by the words around it, because these change:
/// `! First copy your one-time code: ABCD-1234` in version 2.46 of `gh`, and
/// `! One-time code (ABCD-1234) copied to clipboard` in 2.108. A code that is
/// not found ends the sign-in, although GitHub would accept it.
fn find_code(line: &str) -> Option<String> {
    let is_part = |part: &str| {
        let known = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
        part.len() == 4 && part.bytes().all(known)
    };
    line.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-')
        .find(|word| {
            word.split_once('-')
                .is_some_and(|(first, second)| is_part(first) && is_part(second))
        })
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{find_code, locate, usual_places};
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    #[test]
    fn finds_the_code() {
        for line in [
            "! First copy your one-time code: AB12-CD34",
            "! One-time code (AB12-CD34) copied to clipboard",
            "  AB12-CD34\r",
        ] {
            assert_eq!(find_code(line).as_deref(), Some("AB12-CD34"), "{line}");
        }
        for line in [
            "",
            "one-time code: <script>",
            "Open this URL to continue in your web browser: https://github.com/login/device",
            "one-time code: AB12-CD345",
            "one-time code: AB12-CD34-EF56",
        ] {
            assert_eq!(find_code(line), None, "{line}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn says_why_gh_did_not_sign_out() {
        use super::Gh;
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let gh = folder.path().join("gh");
        let says = "#!/bin/sh\necho 'The value of GH_TOKEN is being used' >&2\nexit 1\n";
        std::fs::write(&gh, says).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = Gh::new(gh.to_str().unwrap()).logout(Some("ann")).await;
        let error = error.unwrap_err();
        assert_eq!(error.code, "github_logout_failed");
        assert!(error.detail.contains("GH_TOKEN"), "{}", error.detail);
    }

    #[test]
    fn knows_where_the_installers_put_it() {
        let variable = |name: &str| match name {
            "ProgramFiles" => Some(OsString::from("programs")),
            "LOCALAPPDATA" => Some(OsString::from("local")),
            _ => None,
        };
        let windows = usual_places("windows", variable);
        let expected = [
            Path::new("programs").join("GitHub CLI").join("gh.exe"),
            Path::new("local")
                .join("Microsoft/WinGet/Links")
                .join("gh.exe"),
        ];
        assert_eq!(windows, expected);
        // Without the variable, or with an empty one, it is not looked for in the current folder.
        assert_eq!(usual_places("windows", |_| None), Vec::<PathBuf>::new());
        assert!(usual_places("windows", |_| Some(OsString::new())).is_empty());
        assert_eq!(usual_places("macos", |_| None).len(), 2);
        assert!(usual_places("linux", variable).is_empty());
    }

    #[test]
    fn finds_it_beside_the_path_and_prefers_the_one_on_it() {
        let folder = tempfile::tempdir().unwrap();
        let (on_path, usual) = (folder.path().join("bin"), folder.path().join("usual/gh"));
        let paths = on_path.as_os_str();
        let places = [folder.path().join("missing"), usual.clone()];
        // Not installed: the name alone, so that starting it says so.
        assert_eq!(locate("gh", paths, &places), Path::new("gh"));
        std::fs::create_dir_all(usual.parent().unwrap()).unwrap();
        std::fs::write(&usual, "").unwrap();
        // Installed while this program runs.
        assert_eq!(locate("gh", paths, &places), usual);
        std::fs::create_dir_all(&on_path).unwrap();
        let file = format!("gh{}", std::env::consts::EXE_SUFFIX);
        std::fs::write(on_path.join(file), "").unwrap();
        assert_eq!(locate("gh", paths, &places), Path::new("gh"));
    }
}
