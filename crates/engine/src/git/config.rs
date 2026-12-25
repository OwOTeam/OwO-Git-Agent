//! Git settings that decide about signing.

use serde::Deserialize;

use super::Git;
use super::run::{Network, failure};
use crate::error::Result;

/// For whom a setting is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigScope {
    /// Every repository of the user.
    All,
    Project,
}

impl Git {
    /// The value that is in effect, wherever it was set.
    pub async fn config(&self, name: &str) -> Result<Option<String>> {
        self.read_config(&["config", "--get", name]).await
    }

    pub async fn config_flag(&self, name: &str) -> Result<bool> {
        let value = self
            .read_config(&["config", "--type=bool", "--get", name])
            .await?;
        Ok(value.as_deref() == Some("true"))
    }

    /// A setting that names a file. Git replaces `~` in it.
    pub(super) async fn config_path(&self, name: &str) -> Result<Option<String>> {
        self.read_config(&["config", "--type=path", "--get", name])
            .await
    }

    /// Whether the project itself has a value, which wins over the user's.
    pub async fn has_own_config(&self, name: &str) -> Result<bool> {
        let value = self
            .read_config(&["config", "--local", "--get", name])
            .await;
        // Outside of a repository there are no such settings.
        Ok(value.is_ok_and(|value| value.is_some()))
    }

    /// Where Git finds a program. It looks into more folders than others do.
    pub async fn finds_program(&self, name: &str) -> Option<String> {
        // Git runs an alias that begins with `!` in its shell. The name is an
        // argument and not part of the text, so nothing in it becomes code.
        let look = if cfg!(windows) {
            // From `/usr/bin/gpg` to a path that Windows knows.
            r#"!f() { p=$(command -v "$1") && cygpath -w "$p"; }; f"#
        } else {
            r#"!f() { command -v "$1"; }; f"#
        };
        let alias = format!("alias.owo-find={look}");
        let found = self.line(&["-c", &alias, "owo-find", name]).await.ok()?;
        (!found.is_empty()).then_some(found)
    }

    async fn read_config(&self, args: &[&str]) -> Result<Option<String>> {
        let output = self.execute(args, None, &[], Network::None).await?;
        match output.status.code() {
            Some(0) => {
                let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                Ok((!text.is_empty()).then_some(text))
            }
            // Not set.
            Some(1) => Ok(None),
            _ => Err(failure(&output)),
        }
    }

    pub async fn set_config(&self, scope: ConfigScope, name: &str, value: &str) -> Result<()> {
        let place = match scope {
            ConfigScope::All => "--global",
            ConfigScope::Project => "--local",
        };
        self.run(&["config", place, name, value]).await?;
        Ok(())
    }
}
