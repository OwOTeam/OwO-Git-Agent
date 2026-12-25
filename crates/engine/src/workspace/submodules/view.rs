//! What the user sees of each submodule. Reads only: nobody is contacted.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use owo_git_domain::address::{split, without_password};
use owo_git_domain::status::{ChangeKind, Status};
use owo_git_domain::submodule::{
    Address, Declared, Noted, Problem, Standing, is_place, is_plain, is_same, read_address, resolve,
};
use serde::Serialize;
use tokio::sync::Semaphore;

use crate::error::{EngineError, Result};
use crate::git::{Git, Home, OperationKind};
use crate::workspace::{PARALLEL_CHECKS, Workspace};

/// Files with changes that are shown by name.
const MOST_NAMES: usize = 20;

/// Fails with a reason that the user is told.
pub(super) type Checked<T> = std::result::Result<T, Problem>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubmoduleView {
    pub path: String,
    pub standing: Standing,
    /// The commit the project notes. `None` in a conflict.
    pub noted: Option<String>,
    pub open: Option<String>,
    /// Somebody works on a branch there. After an update, there is none.
    pub branch: Option<String>,
    /// Where it comes from, after the settings of the user are applied.
    pub address: Option<Address>,
    /// What the project says instead, if that is something else.
    pub written: Option<String>,
    /// The same as it stands in `.gitmodules`, where it can be a relative one.
    pub declared: Option<String>,
    /// The project names a new address, and the user has not agreed to it.
    pub offered: Option<Address>,
    /// On none of the servers that the project itself comes from.
    pub elsewhere: bool,
    /// Going to the noted commit needs an answer of the server.
    pub contact: bool,
    /// Why it cannot go there.
    pub problem: Option<Problem>,
    /// Files with changes that Git knows.
    pub changed: usize,
    /// The first of them.
    pub changes: Vec<String>,
    pub untracked: usize,
    pub operation: Option<OperationKind>,
    /// Submodules of its own.
    pub inner: usize,
}

/// A submodule with all that is needed to change it.
pub(super) struct Look {
    pub view: SubmoduleView,
    pub name: String,
    pub home: Home,
    /// Complete addresses. They can hold a password, so they stay here.
    pub used: Option<String>,
    pub offered: Option<String>,
}

/// What Git knows about all of them.
pub(super) struct Facts {
    git: Git,
    declared: Vec<Declared>,
    agreed: HashMap<String, String>,
    remotes: Vec<String>,
    /// The address that relative ones build on.
    base: Option<String>,
}

impl Workspace {
    pub async fn submodules(&self, id: &str) -> Result<Vec<SubmoduleView>> {
        let git = self.git(id)?;
        let noted = git.noted_submodules().await?;
        if noted.is_empty() {
            return Ok(Vec::new());
        }
        let facts = Arc::new(Facts::read(git).await?);
        let limit = Arc::new(Semaphore::new(PARALLEL_CHECKS));
        let mut looks = Vec::new();
        for one in noted {
            let (facts, limit) = (Arc::clone(&facts), Arc::clone(&limit));
            looks.push(tokio::spawn(async move {
                let _permit = limit.acquire_owned().await;
                facts.look(one).await
            }));
        }
        let mut views = Vec::new();
        for look in looks {
            let look = look.await;
            let look = look.map_err(|error| EngineError::new("io_failed", error.to_string()))?;
            views.push(look?.view);
        }
        Ok(views)
    }
}

/// One of them, as it is right now.
pub(super) async fn look_at(git: &Git, path: &str) -> Result<Look> {
    let found = git.submodules_among(&[path.to_owned()]).await?;
    let Some(noted) = found.into_iter().next() else {
        return Err(EngineError::code("git_state_changed"));
    };
    Facts::read(git.clone()).await?.look(noted).await
}

impl Facts {
    pub async fn read(git: Git) -> Result<Self> {
        let remotes = git.remote_addresses().await?;
        let main = git.main_remote().await?;
        let base = remotes.iter().find(|(name, _)| *name == main);
        Ok(Facts {
            declared: git.declared_submodules().await?,
            agreed: git.agreed_addresses().await?,
            base: base.map(|(_, url)| url.clone()),
            remotes: remotes.into_iter().map(|(_, url)| url).collect(),
            git,
        })
    }

    /// The entry of `.gitmodules` for this folder.
    fn declared(&self, path: &str) -> Checked<&Declared> {
        let mut found = self.declared.iter().filter(|one| one.path == path);
        let one = found.next().ok_or(Problem::NoAddress)?;
        // With two, nobody can say which address Git would take.
        if found.next().is_some() || !is_plain(&one.name) {
            return Err(Problem::Odd);
        }
        Ok(one)
    }

    async fn look(&self, noted: Noted) -> Result<Look> {
        let path = noted.path;
        let declared = self.declared(&path);
        let name = declared.map_or("", |one| one.name.as_str());
        let home = if is_place(&path) {
            self.git.submodule_home(name, &path).await?
        } else {
            Home::Taken
        };
        let own = (home == Home::Open).then(|| Git::new(self.git.path().join(&path)));
        let inside = Inside::read(own.as_ref()).await;

        let standing = match (&noted.commit, &own) {
            (None, _) => Standing::Conflict,
            (_, None) => Standing::Missing,
            (Some(noted), Some(own)) => match &inside.open {
                Some(open) => own.standing(noted, open).await?,
                None => Standing::Unknown,
            },
        };
        let contact = match (&noted.commit, &home) {
            (None, _) | (_, Home::Taken) => false,
            (Some(_), Home::Nowhere) => true,
            (Some(commit), Home::Stored(place)) => !Git::of_history(place).has_commit(commit).await,
            (Some(commit), Home::Open) => match &own {
                Some(own) => !own.has_commit(commit).await,
                None => true,
            },
        };

        let offered = declared.and_then(|one| self.complete(one, self.base.as_deref()));
        let known = match &home {
            Home::Open => own_address(own.as_ref()).await?,
            Home::Stored(place) => first(Git::of_history(place).remote_addresses().await?),
            _ => None,
        };
        let known = known.or_else(|| self.agreed.get(name).cloned());
        let changed = declared.is_ok_and(|one| self.is_new(one, known.as_deref()));
        let used = known.map_or_else(|| offered.clone(), Ok);
        let first_time = home == Home::Nowhere;
        let place = own.as_ref().unwrap_or(&self.git);
        let address = match &used {
            Ok(url) => read(place, url, first_time).await?,
            Err(problem) => Err(*problem),
        };
        let offered = offered.ok().filter(|_| changed);
        let offered_address = match &offered {
            Some(url) => read(place, url, first_time).await?.ok(),
            None => None,
        };
        let problem = match (&declared, &home) {
            _ if !is_place(&path) => Some(Problem::Odd),
            (_, Home::Taken) => Some(Problem::Taken),
            (Err(problem), _) => Some(*problem),
            _ if contact => address.as_ref().err().copied(),
            _ => None,
        };
        let address = address.ok();
        let shown = offered_address.as_ref().or(address.as_ref());
        let view = SubmoduleView {
            standing,
            noted: noted.commit,
            open: inside.open,
            branch: inside.branch,
            written: self.written(declared.ok(), shown),
            declared: declared
                .ok()
                .and_then(|one| one.url.as_deref())
                .map(shortened),
            elsewhere: shown.is_some_and(|address| self.is_elsewhere(address)),
            offered: offered_address,
            address,
            contact,
            problem,
            changed: inside.changed.len(),
            changes: inside.changed.into_iter().take(MOST_NAMES).collect(),
            untracked: inside.untracked,
            operation: inside.operation,
            inner: inside.inner,
            path,
        };
        Ok(Look {
            name: name.to_owned(),
            home,
            used: used.ok(),
            offered: offered.filter(|_| view.offered.is_some()),
            view,
        })
    }

    /// On none of the servers that the project itself comes from.
    pub fn is_elsewhere(&self, address: &Address) -> bool {
        let known = self.remotes.iter().flat_map(|url| read_address(url));
        let mut hosts = known.map(|address| address.host).peekable();
        hosts.peek().is_some() && hosts.all(|host| host != address.host)
    }

    /// What an address of the user leads to: the complete one, and the one that
    /// is contacted. `own` is the submodule, if it is here already.
    pub async fn offer(&self, url: &str, own: Option<&Git>) -> Result<Checked<(String, Address)>> {
        let clear = split(url).is_some_and(|parts| parts.clear);
        if clear && without_password(url).1 {
            return Ok(Err(Problem::Password));
        }
        let whole = match resolve(url, self.base.as_deref()) {
            Ok(whole) => whole,
            Err(problem) => return Ok(Err(problem)),
        };
        let place = own.unwrap_or(&self.git);
        let address = read(place, &whole, own.is_none()).await?;
        Ok(address.map(|address| (whole, address)))
    }

    /// The branch to follow, as the project says.
    pub fn followed(&self, path: &str) -> Option<&str> {
        self.declared(path).ok()?.branch.as_deref()
    }

    fn complete(&self, one: &Declared, base: Option<&str>) -> Checked<String> {
        resolve(one.url.as_deref().ok_or(Problem::NoAddress)?, base)
    }

    /// Whether `.gitmodules` leads somewhere else than what is in use. Building
    /// on another remote of the project is no reason to ask again.
    fn is_new(&self, one: &Declared, known: Option<&str>) -> bool {
        let Some(known) = known else {
            return false;
        };
        let bases = self.remotes.iter().map(|url| Some(url.as_str()));
        let mut all = bases
            .chain([None])
            .flat_map(|base| self.complete(one, base));
        !all.any(|url| is_same(&url, known))
    }

    /// The address in the project, unless it says the same as the one shown.
    fn written(&self, one: Option<&Declared>, shown: Option<&Address>) -> Option<String> {
        let whole = self.complete(one?, self.base.as_deref()).ok()?;
        let whole = shortened(&whole);
        let same = shown.is_some_and(|address| is_same(&address.url, &whole));
        (!same).then_some(whole)
    }
}

/// Without a password.
fn shortened(url: &str) -> String {
    without_password(url).0
}

/// The address that is contacted in the end. The settings of the user can turn
/// it into another one, so both have to be fine.
async fn read(git: &Git, url: &str, first_time: bool) -> Result<Checked<Address>> {
    if let Err(problem) = read_address(url) {
        return Ok(Err(problem));
    }
    Ok(read_address(&git.contacted(url, first_time).await?))
}

async fn own_address(own: Option<&Git>) -> Result<Option<String>> {
    let Some(own) = own else {
        return Ok(None);
    };
    let main = own.main_remote().await?;
    let mut all = own.remote_addresses().await?.into_iter();
    Ok(all.find(|(name, _)| *name == main).map(|(_, url)| url))
}

fn first(all: Vec<(String, String)>) -> Option<String> {
    let origin = all.iter().find(|(name, _)| name == "origin").cloned();
    origin
        .or_else(|| all.into_iter().next())
        .map(|(_, url)| url)
}

/// What is going on in the folder of a submodule.
#[derive(Default)]
struct Inside {
    open: Option<String>,
    branch: Option<String>,
    changed: BTreeSet<String>,
    untracked: usize,
    operation: Option<OperationKind>,
    inner: usize,
}

impl Inside {
    /// One that cannot be read does not hide the others.
    async fn read(own: Option<&Git>) -> Self {
        let Some(own) = own else {
            return Inside::default();
        };
        let found = tokio::try_join!(own.status(), own.operation(), own.declared_submodules());
        let Ok((status, operation, inner)) = found else {
            return Inside::default();
        };
        let new = |kind: ChangeKind| kind == ChangeKind::Untracked;
        Inside {
            open: own.head().await,
            branch: status.branch.clone(),
            untracked: status.unstaged.iter().filter(|one| new(one.kind)).count(),
            changed: known_changes(&status),
            operation: operation.map(|running| running.kind),
            inner: inner.len(),
        }
    }
}

/// Files that Git knows and that are not as committed.
fn known_changes(status: &Status) -> BTreeSet<String> {
    let changes = status.staged.iter().chain(&status.unstaged);
    let changes = changes.filter(|one| one.kind != ChangeKind::Untracked);
    let conflicts = status.conflicts.iter().map(|one| one.path.clone());
    changes
        .map(|one| one.path.clone())
        .chain(conflicts)
        .collect()
}
