//! Only executables live on PATH. The parent holds two turn-scoped keys,
//! one for Git and one for the restricted stdio bridge.
use super::{Live, Workspace, lock};
use crate::{EngineError, Result, hold::Gate, store::Home};
use std::sync::Arc;
use tempfile::TempDir;

pub(super) struct Access {
    pub live: Arc<Live>,
    pub connection: String,
    bridge: Option<String>,
    git: Option<Gate>,
    directory: Option<TempDir>,
}

impl Access {
    pub fn new(workspace: &Workspace, live: &Arc<Live>, address: &str) -> Result<Self> {
        let mut access = Self {
            live: Arc::clone(live),
            connection: super::super::terminals::random_id()?,
            bridge: None,
            git: None,
            directory: None,
        };
        if let Some(bin) = workspace.tasks.guard.get() {
            let port = reqwest::Url::parse(address)
                .ok()
                .and_then(|u| u.port_or_known_default())
                .ok_or_else(|| EngineError::code("agent_failed"))?;
            let dir = tempfile::Builder::new().prefix("turn-").tempdir_in(bin)?;
            #[cfg(unix)]
            std::fs::set_permissions(
                dir.path(),
                std::os::unix::fs::PermissionsExt::from_mode(0o700),
            )?;
            #[cfg(windows)]
            private_turn(dir.path())?;
            let home = Home::isolated_in(dir.path());
            access.git = Some(Gate::open(&home, port)?);
            let bridge = crate::keyed::new_key()?;
            crate::store::write_json(&dir.path().join("bridge.json"), &(port, &bridge))?;
            access.bridge = Some(bridge);
            let tools = dir.path().join("bin");
            std::fs::create_dir(&tools)?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(bin.join("git"), tools.join("git"))?;
            #[cfg(not(unix))]
            std::fs::copy(bin.join("git.exe"), tools.join("git.exe"))?;
            access.directory = Some(dir);
        }
        Ok(access)
    }

    pub fn folder(&self) -> Option<std::path::PathBuf> {
        self.directory.as_ref().map(|d| d.path().join("bin"))
    }
}

impl Live {
    pub(super) fn open_round(&self, connection: &str) {
        self.disconnect();
        *lock(&self.round) = Some((connection.to_owned(), Default::default()));
    }

    // Register a waiter under the same lock that clears it on disconnect.
    pub(in crate::workspace) fn in_round<T>(
        &self,
        connection: &str,
        f: impl FnOnce(&tokio_util::sync::CancellationToken) -> T,
    ) -> Result<T> {
        let round = lock(&self.round);
        let (_, stop) = round
            .as_ref()
            .filter(|(id, _)| id == connection)
            .ok_or_else(|| EngineError::code("signed_out"))?;
        Ok(f(stop))
    }
}

impl super::Tasks {
    pub fn bridge(&self, token: &str) -> Option<(Arc<Live>, String)> {
        let keys = lock(&self.tokens);
        let access = keys.values().find(|access| {
            access
                .bridge
                .as_ref()
                .is_some_and(|key| crate::keyed::same(key, token))
        })?;
        Some((Arc::clone(&access.live), access.connection.clone()))
    }

    pub fn caller(&self, token: &str) -> Option<(Arc<Live>, String)> {
        lock(&self.tokens)
            .get(token)
            .map(|a| (Arc::clone(&a.live), a.connection.clone()))
    }
}

impl Workspace {
    pub(in crate::workspace) fn git_greeting(&self, key: &str) -> Option<String> {
        lock(&self.tasks.tokens)
            .values()
            .filter_map(|a| a.git.as_ref())
            .map(Gate::greeting)
            .find(|gate| gate.accepts(key))
            .map(|gate| gate.answer)
    }

    pub fn git_proof(&self, key: &str) -> Result<String> {
        lock(&self.tasks.tokens)
            .values()
            .filter_map(|a| a.git.as_ref())
            .find(|gate| gate.accepts(key))
            .map(|gate| gate.answer.clone())
            .ok_or_else(|| EngineError::code("signed_out"))
    }

    pub(super) fn git_access(&self, key: &str) -> Result<(Arc<Live>, String)> {
        let tokens = lock(&self.tasks.tokens);
        let access = tokens
            .values()
            .find(|a| a.git.as_ref().is_some_and(|gate| gate.accepts(key)))
            .ok_or_else(|| EngineError::code("signed_out"))?;
        Ok((Arc::clone(&access.live), access.connection.clone()))
    }
}

// Create the credentials only after removing inherited grants. Use the
// account SID because names may be localized or shared by different domains.
#[cfg(windows)]
fn private_turn(path: &std::path::Path) -> Result<()> {
    use std::process::Command;
    let failed = || EngineError::code("agent_failed");
    let system = std::env::var_os("SystemRoot").ok_or_else(failed)?;
    let bin = std::path::Path::new(&system).join("System32");
    let user = crate::hidden::hide(&mut Command::new(bin.join("whoami.exe")))
        .args(["/user", "/fo", "csv", "/nh"])
        .output()?;
    let row = String::from_utf8_lossy(&user.stdout);
    let sid = row
        .trim()
        .rsplit(',')
        .next()
        .unwrap_or_default()
        .trim_matches('"');
    if !user.status.success()
        || !sid.starts_with("S-1-")
        || !sid[2..].bytes().all(|c| c.is_ascii_digit() || c == b'-')
    {
        return Err(failed());
    }
    let acl = crate::hidden::hide(&mut Command::new(bin.join("icacls.exe")))
        .arg(path)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("*{sid}:(OI)(CI)F"))
        .output()?;
    if !acl.status.success() {
        return Err(failed());
    }
    Ok(())
}
