use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::{Catalog, Search, Shell, Style};

const IN_PATH: &[&str] = &[
    "bash", "zsh", "fish", "nu", "pwsh", "sh", "dash", "ksh", "tcsh", "csh", "elvish", "xonsh",
];

impl Search<'_> {
    pub(super) fn unix(&self, list: &str, shell: Option<&OsStr>, mac: bool) -> Catalog {
        let fallback = Path::new("/bin/sh");
        // Keep the system's login choice and the arguments used before the selector existed.
        let system_style = if mac { Style::Login } else { Style::Plain };
        let as_system = |path: PathBuf| {
            let name = path.file_name()?.to_str()?.to_owned();
            self.shell(path, &name, system_style)
        };
        let system = shell
            .and_then(|program| {
                let path = Path::new(program);
                if path.is_absolute() {
                    as_system(path.to_path_buf())
                } else if path.file_name() == Some(program) {
                    self.on_path(program.to_str()?).find_map(as_system)
                } else {
                    None
                }
            })
            .or_else(|| as_system(fallback.to_path_buf()));
        let mut catalog = Catalog {
            system,
            ..Catalog::default()
        };
        let from_path = IN_PATH.iter().flat_map(|name| self.on_path(name));
        let from_list = list
            .lines()
            .map(|line| line.split('#').next().unwrap_or_default().trim())
            .filter(|line| !line.is_empty())
            .map(PathBuf::from);
        let system_path = catalog.system.as_ref().map(|shell| shell.path.clone());
        for path in system_path.into_iter().chain(from_path).chain(from_list) {
            if let Some(shell) = self.unix_shell(path) {
                catalog.add(shell);
            }
        }
        catalog
    }

    fn unix_shell(&self, path: PathBuf) -> Option<Shell> {
        let name = path.file_name()?.to_str()?.to_owned();
        if excluded(&name) {
            return None;
        }
        let style = match name.as_str() {
            "fish" | "nu" => Style::LongLogin,
            "pwsh" => Style::PowerShell,
            "ash" | "bash" | "csh" | "dash" | "ksh" | "sh" | "tcsh" | "zsh" => Style::Login,
            _ => Style::Plain,
        };
        let shell = self.shell(path, &name, style)?;
        let real_name = shell.real.file_name()?.to_str()?;
        (!excluded(real_name)).then_some(shell)
    }
}

fn excluded(name: &str) -> bool {
    matches!(
        name,
        "rbash"
            | "rksh"
            | "rzsh"
            | "rsh"
            | "git-shell"
            | "nologin"
            | "false"
            | "true"
            | "sync"
            | "shutdown"
            | "halt"
    )
}
