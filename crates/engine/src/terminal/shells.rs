//! Discovers shells through files and the service environment, without running them.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use portable_pty::CommandBuilder;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::{EngineError, Result};
use crate::true_path::true_path;

pub type ShellId = u64;

#[derive(Debug, Clone, Serialize)]
pub struct ShellChoice {
    pub id: ShellId,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShellChoices {
    pub available: Vec<ShellChoice>,
    pub system: Option<String>,
    pub preferred: Option<ShellId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    #[cfg(any(not(windows), test))]
    Login,
    LongLogin,
    PowerShell,
    #[cfg(any(windows, all(test, unix)))]
    GitBash,
}

impl Style {
    fn needs_utf8_locale(self) -> bool {
        match self {
            #[cfg(any(windows, all(test, unix)))]
            Self::GitBash => true,
            _ => cfg!(unix),
        }
    }
}

#[derive(Debug)]
pub(super) struct Shell {
    pub name: String,
    path: PathBuf,
    real: PathBuf,
    style: Style,
}

impl Shell {
    pub(super) fn command(&self, selected: bool) -> CommandBuilder {
        // Keep the original absolute path and thus argv[0]; sh can be a link to bash.
        let mut command = CommandBuilder::new(&self.path);
        match self.style {
            Style::Plain => {}
            #[cfg(any(not(windows), test))]
            Style::Login => command.arg("-l"),
            Style::LongLogin => command.arg("--login"),
            Style::PowerShell => command.arg("-NoLogo"),
            #[cfg(any(windows, all(test, unix)))]
            Style::GitBash => {
                command.args(["--login", "-i"]);
                command.env("CHERE_INVOKING", "1");
            }
        }
        if selected && self.style.needs_utf8_locale() {
            utf8(&mut command);
        }
        command
    }
}

fn utf8(command: &mut CommandBuilder) {
    let effective = ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .filter_map(|name| command.get_env(name).and_then(OsStr::to_str))
        .find(|value| !value.is_empty())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !effective.contains("utf-8") && !effective.contains("utf8") {
        command.env_remove("LC_ALL");
        let locale = if cfg!(target_os = "macos") {
            "UTF-8"
        } else {
            "C.UTF-8"
        };
        command.env("LC_CTYPE", locale);
    }
}

#[derive(Default)]
pub(crate) struct Catalog {
    system: Option<Shell>,
    available: BTreeMap<ShellId, Shell>,
}

impl Catalog {
    pub(crate) fn discover(exclude: impl Iterator<Item = PathBuf>) -> Self {
        let cwd = std::env::current_dir()
            .ok()
            .and_then(|path| true_path(path).ok());
        let search = Search {
            paths: std::env::var_os("PATH")
                .map(|path| std::env::split_paths(&path).collect())
                .unwrap_or_default(),
            exclude: exclude.filter_map(|path| true_path(path).ok()).collect(),
            cwd,
            executable: &executable,
        };
        #[cfg(windows)]
        {
            let folders = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
                .into_iter()
                .filter_map(env_path)
                .collect::<Vec<_>>();
            let local = env_path("LOCALAPPDATA");
            let system = env_path("SystemRoot").map(|path| path.join("System32"));
            search.windows(&folders, local.as_deref(), system.as_deref(), &subfolders)
        }
        #[cfg(not(windows))]
        {
            let list = std::fs::read_to_string("/etc/shells").unwrap_or_default();
            let shell = std::env::var_os("SHELL").filter(|value| !value.is_empty());
            search.unix(&list, shell.as_deref(), cfg!(target_os = "macos"))
        }
    }

    fn add(&mut self, shell: Shell) {
        // An update can move an installation. The same shell keeps its number,
        // and removing an entry never causes another shell to take its number.
        let digest = Sha256::digest(shell.name.as_bytes());
        let mut bytes = [0; 8];
        bytes[2..].copy_from_slice(&digest[..6]);
        if !self
            .available
            .values()
            .any(|other| other.real == shell.real)
        {
            self.available
                .entry(u64::from_be_bytes(bytes))
                .or_insert(shell);
        }
    }

    pub(crate) fn choices(&self, preferred: Option<ShellId>) -> ShellChoices {
        let mut available: Vec<_> = self
            .available
            .iter()
            .map(|(&id, shell)| ShellChoice {
                id,
                name: shell.name.clone(),
            })
            .collect();
        available.sort_by(|left, right| left.name.cmp(&right.name));
        ShellChoices {
            available,
            system: self.system.as_ref().map(|shell| shell.name.clone()),
            preferred,
        }
    }

    pub(crate) fn check(&self, id: Option<ShellId>) -> Result<()> {
        if id.is_some_and(|id| !self.available.contains_key(&id)) {
            return Err(EngineError::new("bad_request", "shell"));
        }
        Ok(())
    }

    pub(crate) fn start(
        &self,
        folder: &Path,
        columns: u16,
        rows: u16,
        preferred: Option<ShellId>,
        once: Option<ShellId>,
    ) -> Result<(super::Terminal, String, bool)> {
        self.check(once)?;
        let wanted = once.or(preferred);
        if let Some(shell) = wanted.and_then(|id| self.available.get(&id)) {
            match super::Terminal::spawn(folder, columns, rows, shell.command(true)) {
                Err(_) if once.is_none() && executable(&shell.path).is_none() => {}
                result => return result.map(|terminal| (terminal, shell.name.clone(), false)),
            }
        }
        let shell = self
            .system
            .as_ref()
            .ok_or_else(|| EngineError::code("terminal_failed"))?;
        let terminal = super::Terminal::spawn(folder, columns, rows, shell.command(false))?;
        Ok((terminal, shell.name.clone(), wanted.is_some()))
    }
}

struct Search<'a> {
    paths: Vec<PathBuf>,
    exclude: Vec<PathBuf>,
    cwd: Option<PathBuf>,
    executable: &'a dyn Fn(&Path) -> Option<PathBuf>,
}

impl Search<'_> {
    fn file(&self, path: &Path) -> Option<PathBuf> {
        if !path.is_absolute() || self.blocked(path) {
            return None;
        }
        let real = (self.executable)(path)?;
        (!self.blocked(&real)).then_some(real)
    }

    fn blocked(&self, path: &Path) -> bool {
        self.exclude.iter().any(|root| path.starts_with(root))
            || self
                .cwd
                .as_deref()
                .is_some_and(|cwd| path.parent() == Some(cwd))
    }

    fn shell(&self, path: PathBuf, name: &str, style: Style) -> Option<Shell> {
        let real = self.file(&path)?;
        Some(Shell {
            name: name.to_owned(),
            path,
            real,
            style,
        })
    }

    fn on_path<'a>(&'a self, name: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
        self.paths
            .iter()
            .filter(|path| path.is_absolute())
            .map(move |path| path.join(name))
    }
}

fn executable(path: &Path) -> Option<PathBuf> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return None;
        }
    }
    true_path(path).ok()
}
#[cfg(any(not(windows), test))]
mod unix;
#[cfg(any(windows, all(test, unix)))]
mod windows;

#[cfg(windows)]
fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    path.is_absolute().then_some(path)
}

#[cfg(windows)]
fn subfolders(path: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .file_type()
                .is_ok_and(|kind| kind.is_dir() || kind.is_symlink())
        })
        .map(|entry| entry.path())
        .collect()
}

#[cfg(all(test, unix))]
mod tests;
