use std::path::{Path, PathBuf};

use super::{Catalog, Search, Style};

const POWERSHELL: &str = "Windows PowerShell";

impl Search<'_> {
    pub(super) fn windows(
        &self,
        program_files: &[PathBuf],
        local: Option<&Path>,
        system: Option<&Path>,
        folders: &dyn Fn(&Path) -> Vec<PathBuf>,
    ) -> Catalog {
        let powershell = system.map(|dir| {
            dir.join("WindowsPowerShell")
                .join("v1.0")
                .join("powershell.exe")
        });
        let mut catalog = Catalog {
            system: powershell
                .as_ref()
                .and_then(|path| self.shell(path.clone(), POWERSHELL, Style::Plain)),
            ..Catalog::default()
        };
        if let Some(shell) = powershell.and_then(|path| self.shell(path, POWERSHELL, Style::Plain))
        {
            catalog.add(shell);
        }
        if let Some(shell) =
            system.and_then(|dir| self.shell(dir.join("cmd.exe"), "cmd", Style::Plain))
        {
            catalog.add(shell);
        }
        let installed = program_files.iter().flat_map(|dir| {
            let mut versions = folders(&dir.join("PowerShell"));
            // Prefer a stable installation if no version is on PATH.
            versions.sort_by_key(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .and_then(|name| name.parse::<u32>().ok())
            });
            versions.into_iter().rev().map(|dir| dir.join("pwsh.exe"))
        });
        if let Some(shell) = self
            .on_path("pwsh.exe")
            .chain(installed)
            .find_map(|path| self.shell(path, "PowerShell 7", Style::PowerShell))
        {
            catalog.add(shell);
        }
        if let Some(shell) = self
            .on_path("nu.exe")
            .find_map(|path| self.shell(path, "Nushell", Style::LongLogin))
        {
            catalog.add(shell);
        }

        // Like Git's own lookup, use the programs inside its installation.
        // Look relative to git.exe; searching for bash.exe in PATH finds WSL.
        let installed_git = program_files
            .iter()
            .map(|dir| dir.join("Git"))
            .chain(local.map(|dir| dir.join("Programs").join("Git")))
            .map(|root| root.join("cmd").join("git.exe"));
        let git_bash = self
            .on_path("git.exe")
            .chain(installed_git)
            .find_map(|git| {
                let git = self.file(&git)?;
                let dir = git.parent()?;
                let root = dir.parent()?;
                match dir.file_name()?.to_str()?.to_ascii_lowercase().as_str() {
                    "cmd" => self.git_bash(root),
                    "bin" => self.git_bash(root).or_else(|| {
                        let name = root.file_name()?.to_str()?.to_ascii_lowercase();
                        if name.starts_with("mingw") || name == "clangarm64" {
                            self.git_bash(root.parent()?)
                        } else {
                            None
                        }
                    }),
                    _ => None,
                }
            });
        if let Some(shell) = git_bash {
            catalog.add(shell);
        }
        catalog
    }

    fn git_bash(&self, root: &Path) -> Option<super::Shell> {
        self.shell(
            root.join("bin").join("bash.exe"),
            "Git Bash",
            Style::GitBash,
        )
    }
}
