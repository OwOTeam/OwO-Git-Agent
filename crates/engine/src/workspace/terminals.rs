//! Shells that are open, by project.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::store::{read_terminal_shell, write_terminal_shell};
use crate::terminal::{Catalog, Terminal};
pub use crate::terminal::{ShellChoice, ShellChoices, ShellId};

/// More are most likely a mistake.
const MOST_TERMINALS: usize = 12;

#[derive(Default)]
pub(super) struct Terminals(Mutex<TerminalSet>);

#[derive(Default)]
struct TerminalSet {
    open: HashMap<String, Open>,
    stopping: bool,
}

struct Open {
    project: String,
    /// Order in which they were opened.
    number: u64,
    terminal: Arc<Terminal>,
    shell: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TerminalView {
    pub id: String,
    /// The shell has not ended.
    pub running: bool,
    pub shell: String,
    /// The saved shell was gone at launch time.
    pub fallback: bool,
}

impl Workspace {
    pub fn terminal_shells(&self) -> Result<ShellChoices> {
        let catalog = self.shell_catalog(None);
        Ok(catalog.choices(self.preferred_shell()?))
    }

    pub fn save_terminal_shell(&self, shell: Option<ShellId>) -> Result<ShellChoices> {
        let catalog = self.shell_catalog(None);
        catalog.check(shell)?;
        // Serialize edits made from different windows.
        let _settings = lock(&self.settings);
        write_terminal_shell(&self.home.config.join("settings.json"), shell)?;
        Ok(catalog.choices(shell))
    }

    fn preferred_shell(&self) -> Result<Option<ShellId>> {
        let _settings = lock(&self.settings);
        read_terminal_shell(&self.home.config.join("settings.json"))
    }

    fn shell_catalog(&self, folder: Option<&Path>) -> Catalog {
        let projects = self
            .repos()
            .into_iter()
            .map(|repo| PathBuf::from(repo.path));
        let trees = self
            .all_trees()
            .into_iter()
            .map(|tree| PathBuf::from(tree.project.path));
        Catalog::discover(projects.chain(trees).chain(folder.map(Path::to_path_buf)))
    }

    pub fn terminals(&self, id: &str) -> Result<Vec<TerminalView>> {
        self.repo(id)?;
        let terminals = lock(&self.terminals.0);
        let mut own: Vec<_> = terminals
            .open
            .iter()
            .filter(|(_, open)| open.project == id)
            .collect();
        own.sort_by_key(|(_, open)| open.number);
        Ok(own
            .into_iter()
            .map(|(id, open)| TerminalView {
                id: id.clone(),
                running: open.terminal.is_running(),
                shell: open.shell.clone(),
                fallback: false,
            })
            .collect())
    }

    pub fn open_terminal(&self, id: &str, columns: u16, rows: u16) -> Result<TerminalView> {
        self.open_terminal_with(id, columns, rows, None)
    }

    pub fn open_terminal_with(
        &self,
        id: &str,
        columns: u16,
        rows: u16,
        shell: Option<ShellId>,
    ) -> Result<TerminalView> {
        let repo = self.repo(id)?;
        let folder = Path::new(&repo.path);
        if !folder.is_dir() {
            return Err(EngineError::new("folder_missing", repo.path));
        }
        let catalog = self.shell_catalog(Some(folder));
        let preferred = self.preferred_shell()?;
        let mut terminals = lock(&self.terminals.0);
        if terminals.stopping {
            return Err(EngineError::code("cancelled"));
        }
        let open = &mut terminals.open;
        if open.len() >= MOST_TERMINALS {
            return Err(EngineError::code("too_many_terminals"));
        }
        let number = open.values().map(|open| open.number).max().unwrap_or(0) + 1;
        let key = random_id()?;
        let (terminal, shell, fallback) = catalog.start(folder, columns, rows, preferred, shell)?;
        // What is typed and shown is never written to the log.
        tracing::info!(open = open.len() + 1, "terminal opened");
        open.insert(
            key.clone(),
            Open {
                project: repo.id,
                number,
                terminal: Arc::new(terminal),
                shell: shell.clone(),
            },
        );
        Ok(TerminalView {
            id: key,
            running: true,
            shell,
            fallback,
        })
    }

    pub fn terminal(&self, id: &str, terminal: &str) -> Result<Arc<Terminal>> {
        let terminals = lock(&self.terminals.0);
        terminals
            .open
            .get(terminal)
            .filter(|open| open.project == id)
            .map(|open| Arc::clone(&open.terminal))
            .ok_or_else(|| EngineError::code("unknown_terminal"))
    }

    /// Ends the shell and what runs in it.
    pub fn close_terminal(&self, id: &str, terminal: &str) -> Result<()> {
        self.terminal(id, terminal)?.end();
        lock(&self.terminals.0).open.remove(terminal);
        Ok(())
    }

    /// Whether a shell still runs, in any project.
    pub fn has_running_terminals(&self) -> bool {
        let terminals = lock(&self.terminals.0);
        terminals
            .open
            .values()
            .any(|open| open.terminal.is_running())
    }

    /// Before the service stops: it waits for open answers, and the output of a
    /// terminal has no end of its own.
    pub fn close_all_terminals(&self) {
        let open = {
            let mut terminals = lock(&self.terminals.0);
            terminals.stopping = true;
            std::mem::take(&mut terminals.open)
        };
        for open in open.into_values() {
            open.terminal.end();
        }
    }
}

/// Not to be guessed, although the sign-in protects it anyway.
pub(super) fn random_id() -> Result<String> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|_| EngineError::code("no_random"))?;
    Ok(format!("{:016x}", u64::from_be_bytes(bytes)))
}
