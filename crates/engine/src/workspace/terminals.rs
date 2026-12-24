//! Shells that are open, by project.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::terminal::Terminal;

/// More are most likely a mistake.
const MOST_TERMINALS: usize = 12;

#[derive(Default)]
pub(super) struct Terminals(Mutex<HashMap<String, Open>>);

struct Open {
    project: String,
    /// Order in which they were opened.
    number: u64,
    terminal: Arc<Terminal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TerminalView {
    pub id: String,
    /// The shell has not ended.
    pub running: bool,
}

impl Workspace {
    pub fn terminals(&self, id: &str) -> Result<Vec<TerminalView>> {
        self.repo(id)?;
        let open = lock(&self.terminals.0);
        let mut own: Vec<_> = open.iter().filter(|(_, open)| open.project == id).collect();
        own.sort_by_key(|(_, open)| open.number);
        Ok(own
            .into_iter()
            .map(|(id, open)| TerminalView {
                id: id.clone(),
                running: open.terminal.is_running(),
            })
            .collect())
    }

    pub fn open_terminal(&self, id: &str, columns: u16, rows: u16) -> Result<TerminalView> {
        let repo = self.repo(id)?;
        if !Path::new(&repo.path).is_dir() {
            return Err(EngineError::new("folder_missing", repo.path));
        }
        let mut open = lock(&self.terminals.0);
        if open.len() >= MOST_TERMINALS {
            return Err(EngineError::code("too_many_terminals"));
        }
        let number = open.values().map(|open| open.number).max().unwrap_or(0) + 1;
        let terminal = Arc::new(Terminal::start(Path::new(&repo.path), columns, rows)?);
        let key = random_id()?;
        // What is typed and shown is never written to the log.
        tracing::info!(open = open.len() + 1, "terminal opened");
        open.insert(
            key.clone(),
            Open {
                project: repo.id,
                number,
                terminal,
            },
        );
        Ok(TerminalView {
            id: key,
            running: true,
        })
    }

    pub fn terminal(&self, id: &str, terminal: &str) -> Result<Arc<Terminal>> {
        let open = lock(&self.terminals.0);
        open.get(terminal)
            .filter(|open| open.project == id)
            .map(|open| Arc::clone(&open.terminal))
            .ok_or_else(|| EngineError::code("unknown_terminal"))
    }

    /// Ends the shell and what runs in it.
    pub fn close_terminal(&self, id: &str, terminal: &str) -> Result<()> {
        self.terminal(id, terminal)?.end();
        lock(&self.terminals.0).remove(terminal);
        Ok(())
    }

    /// Whether a shell still runs, in any project.
    pub fn has_running_terminals(&self) -> bool {
        let open = lock(&self.terminals.0);
        open.values().any(|open| open.terminal.is_running())
    }

    /// Before the service stops: it waits for open answers, and the output of a
    /// terminal has no end of its own.
    pub fn close_all_terminals(&self) {
        for (_, open) in lock(&self.terminals.0).drain() {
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
