//! A project with a submodule, and a server that has both. The server is the
//! real one of Git, without encryption and only for this computer.

use std::net::TcpListener;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use owo_git_domain::submodule::Standing;
use owo_git_engine::store::Home;
use owo_git_engine::true_path::true_path;
use owo_git_engine::workspace::{SubmoduleView, Updated, Wanted, Workspace};

use super::TestRepo;

pub const PLACE: &str = "libs/图 标";

pub struct World {
    pub repo: TestRepo,
    /// Three commits, all of them on the server.
    pub library: TestRepo,
    pub commits: Vec<String>,
    pub workspace: Workspace,
    pub id: String,
    pub server: Server,
    _home: tempfile::TempDir,
}

pub struct Server {
    pub url: String,
    pub folder: PathBuf,
    contacts: Arc<AtomicUsize>,
    _files: tempfile::TempDir,
}

impl Server {
    fn start() -> Self {
        let files = tempfile::tempdir().unwrap();
        let folder = true_path(files.path()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("git://{}", listener.local_addr().unwrap());
        let contacts = Arc::new(AtomicUsize::new(0));
        let (seen, base) = (Arc::clone(&contacts), folder.clone());
        std::thread::spawn(move || {
            for socket in listener.incoming().map_while(Result::ok) {
                seen.fetch_add(1, Ordering::SeqCst);
                let input = OwnedFd::from(socket.try_clone().unwrap());
                let done = Command::new("git")
                    .args(["daemon", "--inetd", "--export-all"])
                    .arg(format!("--base-path={}", base.display()))
                    .arg(&base)
                    .stdin(Stdio::from(input))
                    .stdout(Stdio::from(OwnedFd::from(socket)))
                    .stderr(Stdio::null())
                    .status();
                done.unwrap();
            }
        });
        Server {
            url,
            folder,
            contacts,
            _files: files,
        }
    }

    /// How often anybody has asked it.
    pub fn contacts(&self) -> usize {
        self.contacts.load(Ordering::SeqCst)
    }

    pub fn address(&self, name: &str) -> String {
        format!("{}/ann/{name}.git", self.url)
    }
}

/// `noted` is the number of the commit that the project notes, from zero. The
/// submodule is not downloaded.
pub async fn world(noted: usize) -> World {
    let server = Server::start();
    let library = TestRepo::empty();
    let mut commits = Vec::new();
    for number in 1..=3 {
        library.write("icon.txt", &format!("version {number}\n"));
        library.commit(&format!("version {number}"));
        commits.push(library.head());
    }
    let bare = server.folder.join("ann/lib.git");
    library.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);

    let repo = TestRepo::new();
    repo.git(&["remote", "add", "origin", &server.address("shop")]);
    declare(&repo, "icons", PLACE, "../lib.git");
    note(&repo, PLACE, &commits[noted]);
    repo.git(&["commit", "-q", "-m", "use the icons"]);
    std::fs::create_dir_all(repo.path.join(PLACE)).unwrap();

    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    World {
        repo,
        library,
        commits,
        workspace,
        id,
        server,
        _home: home,
    }
}

/// Written with Git, so that every value comes back as it is.
pub fn declare(repo: &TestRepo, name: &str, path: &str, url: &str) {
    for (field, value) in [("path", path), ("url", url)] {
        let key = format!("submodule.{name}.{field}");
        repo.git(&["config", "--file", ".gitmodules", &key, value]);
    }
    repo.git(&["add", ".gitmodules"]);
}

/// Works without the submodule.
pub fn note(repo: &TestRepo, path: &str, commit: &str) {
    let entry = format!("160000,{commit},{path}");
    repo.git(&["update-index", "--add", "--cacheinfo", &entry]);
}

impl World {
    pub async fn all(&self) -> Vec<SubmoduleView> {
        self.workspace.submodules(&self.id).await.unwrap()
    }

    pub async fn look(&self) -> SubmoduleView {
        self.all().await.into_iter().next().unwrap()
    }

    /// Agrees to everything as it is shown.
    pub async fn update(&self) -> Updated {
        let seen = as_shown(&self.look().await);
        self.try_update(vec![seen]).await.unwrap().remove(0)
    }

    pub async fn try_update(&self, wanted: Vec<Wanted>) -> Result<Vec<Updated>, &'static str> {
        let done = self.workspace.update_submodules(&self.id, &wanted).await;
        done.map_err(|error| error.code)
    }

    pub async fn downloaded(noted: usize) -> Self {
        let world = world(noted).await;
        let done = world.update().await;
        assert_eq!(done.error, None, "{}", done.detail);
        assert_eq!(world.look().await.standing, Standing::Same);
        world
    }

    /// The submodule itself.
    pub fn inside(&self) -> TestRepo {
        let inside = TestRepo::at(self.repo.path.join(PLACE));
        inside.git(&["config", "user.name", "Test"]);
        inside.git(&["config", "user.email", "test@example.com"]);
        inside.git(&["config", "commit.gpgsign", "false"]);
        inside
    }
}

pub fn as_shown(view: &SubmoduleView) -> Wanted {
    let address = view.address.as_ref().filter(|_| view.contact);
    Wanted {
        path: view.path.clone(),
        commit: view.noted.clone().unwrap_or_default(),
        url: address.map(|address| address.url.clone()),
    }
}
