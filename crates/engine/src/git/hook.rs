//! The hook that looks for secrets when somebody commits outside of this
//! program. It is only written where nothing else is in its place.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::Git;
use crate::error::{EngineError, Result};

const NAME: &str = "pre-commit";
/// Tells our file from one somebody else wrote.
const MARK: &str = "# OwO! Git Agent: secrets";
/// Set for commits from this program, which has asked already.
pub const CHECKED: &str = "OWO_GIT_AGENT_CHECKED";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HookState {
    Off,
    On,
    /// Somebody else has a hook there.
    Taken,
    /// The user keeps hooks in another folder, maybe for all projects.
    Elsewhere,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hook {
    pub state: HookState,
    /// The file it is about.
    pub path: PathBuf,
}

impl Git {
    pub async fn hook(&self) -> Result<Hook> {
        let places = ["rev-parse", "--git-path", "hooks", "--git-common-dir"];
        let places = self.line(&places).await?;
        let mut places = places.lines().map(|place| self.path().join(place));
        let missing = || EngineError::code("git_failed");
        let folder = places.next().ok_or_else(missing)?;
        let usual = places.next().ok_or_else(missing)?.join("hooks");
        let path = folder.join(NAME);
        let state = if folder != usual {
            HookState::Elsewhere
        } else {
            match tokio::fs::read(&path).await {
                Ok(text) if is_ours(&text) => HookState::On,
                Ok(_) => HookState::Taken,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => HookState::Off,
                Err(error) => return Err(error.into()),
            }
        };
        Ok(Hook { state, path })
    }

    /// Whether something in the project looks at a push before it goes out. It
    /// can take minutes and say nothing. Git LFS does its work there, too.
    pub(super) async fn runs_hook_before_push(&self) -> bool {
        let place = ["rev-parse", "--git-path", "hooks/pre-push"];
        let place = self.line(&place).await.unwrap_or_default();
        if !place.is_empty() && can_run(&self.path().join(place)) {
            return true;
        }
        // Newer versions of Git also have them among the settings.
        let named = ["config", "--get-regexp", r"^hook\..*\.event$", "^pre-push$"];
        self.run(&named).await.is_ok()
    }

    /// Writes the hook or takes it away. A hook of somebody else stays.
    pub async fn set_hook(&self, program: Option<&Path>) -> Result<Hook> {
        let hook = self.hook().await?;
        match (hook.state, program) {
            (HookState::Off | HookState::On, Some(program)) => {
                let program = program
                    .to_str()
                    .ok_or_else(|| EngineError::code("bad_path"))?;
                if let Some(folder) = hook.path.parent() {
                    tokio::fs::create_dir_all(folder).await?;
                }
                tokio::fs::write(&hook.path, script(program)).await?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let rights = std::fs::Permissions::from_mode(0o755);
                    tokio::fs::set_permissions(&hook.path, rights).await?;
                }
            }
            (HookState::On, None) => tokio::fs::remove_file(&hook.path).await?,
            (HookState::Off, None) => {}
            (HookState::Taken | HookState::Elsewhere, _) => {
                return Err(EngineError::new(
                    "hook_taken",
                    hook.path.display().to_string(),
                ));
            }
        }
        self.hook().await
    }
}

/// Git leaves out a file that may not be run. On Windows there is no such mark.
fn can_run(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path).map(|file| file.permissions().mode());
        mode.is_ok_and(|mode| mode & 0o111 != 0)
    }
    #[cfg(not(unix))]
    path.is_file()
}

fn is_ours(text: &[u8]) -> bool {
    String::from_utf8_lossy(text)
        .lines()
        .any(|line| line == MARK)
}

/// Git runs hooks with `sh` on every system. On Windows, that shell takes paths
/// with slashes.
fn script(program: &str) -> String {
    let program = if cfg!(windows) {
        program.replace('\\', "/")
    } else {
        program.to_owned()
    };
    let program = program.replace('\'', r"'\''");
    format!(
        "#!/bin/sh
{MARK}
# Looks for secrets before each commit. Switch it off in the settings of the
# project, or delete this file.
[ -n \"${CHECKED}\" ] && exit 0
program='{program}'
if [ -x \"$program\" ]; then
  exec \"$program\" check-secrets
fi
echo 'OwO! Git Agent was not found. Nobody looked for secrets in this commit.' >&2
exit 0
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_in_the_path_does_not_end_it() {
        let text = script("/home/o'neil/owo-git-agent");
        assert!(text.contains(r"program='/home/o'\''neil/owo-git-agent'"));
        assert!(is_ours(text.as_bytes()));
        assert!(!is_ours(b"#!/bin/sh\nnpm test\n"));
    }
}
