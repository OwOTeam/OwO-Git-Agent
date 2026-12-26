//! Stands in for the directory of MCP servers, and for the programs that would
//! download what it names. No test asks the real one.

use std::path::Path;
use std::sync::{Arc, Mutex};

use owo_git_domain::mcp_market::Answers;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Addition, MarketDetail, ServerView, WayKind, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const DEMO: &str = "io.github.example/demo-sql";

pub struct Directory {
    pub url: String,
    pub requests: Arc<Mutex<Vec<String>>>,
    pub entries: Arc<Mutex<Vec<Value>>>,
    /// Sent instead of every answer: the status and the body.
    pub broken: Arc<Mutex<Option<(u16, String)>>>,
    /// The same for a single server, by its name.
    pub odd: Arc<Mutex<Vec<(String, u16, String)>>>,
}

impl Directory {
    pub async fn start(entries: Vec<Value>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let directory = Directory {
            url: format!("http://{}", listener.local_addr().unwrap()),
            requests: Arc::default(),
            entries: Arc::new(Mutex::new(entries)),
            broken: Arc::default(),
            odd: Arc::default(),
        };
        let requests = Arc::clone(&directory.requests);
        let entries = Arc::clone(&directory.entries);
        let broken = Arc::clone(&directory.broken);
        let odd = Arc::clone(&directory.odd);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut buffer = [0; 8192];
                let count = socket.read(&mut buffer).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..count]).into_owned();
                let odd = odd.lock().unwrap().iter().find_map(|(name, status, body)| {
                    let address = format!("/{}/versions/", name.replace('/', "%2F"));
                    let is_meant = request.contains(&address);
                    is_meant.then(|| (*status, body.clone()))
                });
                let answer = broken.lock().unwrap().clone().or(odd);
                let (status, body) =
                    answer.unwrap_or_else(|| answer_to(&request, &entries.lock().unwrap()));
                requests.lock().unwrap().push(request);
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\nlocation: /elsewhere\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(format!("{head}{body}").as_bytes()).await;
            }
        });
        directory
    }

    /// The first lines of all requests.
    pub fn asked(&self) -> Vec<String> {
        let requests = self.requests.lock().unwrap();
        let first = |request: &String| request.lines().next().unwrap_or_default().to_owned();
        requests.iter().map(first).collect()
    }

    pub fn answers(&self, status: u16, body: &str) {
        *self.broken.lock().unwrap() = Some((status, body.to_owned()));
    }

    /// Changes the only entry.
    pub fn change(&self, change: impl FnOnce(&mut Value)) {
        change(&mut self.entries.lock().unwrap()[0]);
    }
}

fn answer_to(request: &str, entries: &[Value]) -> (u16, String) {
    let path = request.split(' ').nth(1).unwrap_or_default();
    if let Some(query) = path.strip_prefix("/v0.1/servers?search=") {
        let words = query
            .split('&')
            .next()
            .unwrap_or_default()
            .replace('+', " ");
        let fits = |entry: &&Value| entry.to_string().to_lowercase().contains(&words);
        let found: Vec<&Value> = entries.iter().filter(fits).collect();
        return (200, json!({ "servers": found }).to_string());
    }
    let wanted = |entry: &&Value| {
        let name = entry["server"]["name"].as_str().unwrap_or_default();
        path == format!("/v0.1/servers/{}/versions/latest", name.replace('/', "%2F"))
    };
    match entries.iter().find(wanted) {
        Some(entry) => (200, entry.to_string()),
        None => (404, json!({ "error": "Server not found" }).to_string()),
    }
}

/// A program for databases that needs a key.
pub fn demo() -> Value {
    json!({
        "server": {
            "name": DEMO, "title": "Demo SQL", "version": "2.4.1",
            "description": "Runs queries in a database",
            "repository": { "url": "https://github.com/example/demo-sql", "source": "github" },
            "packages": [{
                "registryType": "npm", "identifier": "@example/demo-sql", "version": "2.4.1",
                "transport": { "type": "stdio" },
                "packageArguments": [{ "type": "positional", "value": "--read-only" }],
                "environmentVariables": [
                    { "name": "SECRET_WORD", "isRequired": true, "isSecret": true },
                    { "name": "ZONE", "default": "eu" },
                ],
            }],
        },
        "_meta": { "io.modelcontextprotocol.registry/official": {
            "status": "active", "publishedAt": "2026-12-20T08:00:00Z" } },
    })
}

/// The directory, the programs, and a workspace that uses both.
pub struct Market {
    pub directory: Directory,
    pub runners: TempDir,
    pub home: TempDir,
}

impl Market {
    pub async fn new(entries: Vec<Value>) -> Self {
        let runners = tempfile::tempdir().unwrap();
        let program = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/agents/runner");
        for name in ["npx", "uvx"] {
            std::os::unix::fs::symlink(program, runners.path().join(name)).unwrap();
        }
        Market {
            directory: Directory::start(entries).await,
            runners,
            home: tempfile::tempdir().unwrap(),
        }
    }

    /// Lets a workspace use both.
    pub fn lend(&self, workspace: Workspace) -> Workspace {
        let workspace = workspace.with_runners(self.runners.path());
        let address = Some(self.directory.url.as_str());
        workspace.with_mcp_market(address).unwrap()
    }

    pub fn open(&self) -> Arc<Workspace> {
        let home = Home::isolated_in(self.home.path());
        Arc::new(self.lend(Workspace::open(home).unwrap()))
    }

    /// The user has agreed that the directory is asked.
    pub async fn agreed(&self) -> Arc<Workspace> {
        let workspace = self.open();
        workspace.agree_to_mcp_market(true).await.unwrap();
        workspace
    }

    /// How the programs were called.
    pub fn calls(&self) -> Vec<Value> {
        let calls = std::fs::read_to_string(self.runners.path().join("calls"));
        let lines = calls.unwrap_or_default();
        lines
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// From now on, the programs download for ever, with another process below
    /// them as the real ones have.
    pub fn hold(&self) {
        std::fs::write(self.runners.path().join("hold"), "").unwrap();
    }

    /// The numbers of the processes that download, once both are there.
    pub async fn held(&self) -> Vec<String> {
        for _ in 0..200 {
            let text = std::fs::read_to_string(self.runners.path().join("held"));
            let text = text.unwrap_or_default();
            let numbers: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
            if numbers.len() == 2 {
                return numbers;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("nothing was started");
    }
}

/// Waits until these processes are gone.
pub async fn all_ended(numbers: &[String]) -> bool {
    let runs = |number: &String| {
        let mut look = std::process::Command::new("kill");
        let look = look
            .args(["-0", number])
            .stderr(std::process::Stdio::null());
        look.status().unwrap().success()
    };
    for _ in 0..200 {
        if !numbers.iter().any(runs) {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    false
}

pub fn answers(list: &[(&str, &str)]) -> Answers {
    let pairs = list.iter();
    pairs
        .map(|(id, answer)| ((*id).to_owned(), (*answer).to_owned()))
        .collect()
}

/// Agrees to what the service shows for these answers.
pub fn addition(
    workspace: &Workspace,
    detail: &MarketDetail,
    way: WayKind,
    list: &[(&str, &str)],
) -> Addition {
    let answers = answers(list);
    let shown = workspace.show_from_mcp_market(&detail.hash, way, &answers);
    Addition {
        name: detail.server.name.clone(),
        hash: detail.hash.clone(),
        seen: shown.map(|shown| shown.seen).unwrap_or_default(),
        way,
        title: detail.server.title.clone(),
        answers,
    }
}

/// Adds the demo with a key.
pub async fn add_demo(workspace: &Workspace) -> ServerView {
    let detail = workspace.mcp_market_detail(DEMO).await.unwrap();
    let answers = [("variable.SECRET_WORD", "hush")];
    let wish = addition(workspace, &detail, WayKind::Program, &answers);
    workspace.add_from_mcp_market(wish).await.unwrap()
}

/// Everything in a folder as one text, except the keys: without a keyring of
/// the system they are in a file of their own.
pub fn all_files(folder: &Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            text.push_str(&all_files(&path));
        } else if path.file_name().is_some_and(|name| name != "keys.json") {
            text.push_str(&String::from_utf8_lossy(&std::fs::read(&path).unwrap()));
        }
    }
    text
}
