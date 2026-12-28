//! The program as the hook of an agent, and as the service it talks to.

// Every test uses other parts of it.
#![allow(dead_code)]

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use reqwest::{Method, RequestBuilder};
use serde_json::{Value, json};

/// A hook calls within milliseconds. A busy computer needs longer to start it.
const PATIENCE: Duration = Duration::from_secs(10);

pub fn programs() -> [&'static str; 2] {
    // The second one is for Windows, and does the same without the first one.
    [
        env!("CARGO_BIN_EXE_owo-git-agent"),
        env!("CARGO_BIN_EXE_owo-git-agent-start"),
    ]
}

/// Starts the program as an agent does it.
pub fn hook(program: &str, home: &Path, args: [&str; 2], message: &str) -> Child {
    let mut child = Command::new(program)
        .args(args)
        .env("OWO_GIT_AGENT_HOME", home)
        // These tests may run in a task themselves.
        .env_remove("OWO_GIT_AGENT_TASK_URL")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // It would fail here if the program did not read all of it.
    child
        .stdin
        .take()
        .unwrap()
        .write_all(message.as_bytes())
        .unwrap();
    child
}

/// The hook that calls. If it decides by itself, this ends with words instead of never.
pub fn caller(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    loop {
        match listener.accept() {
            Ok((caller, _)) => {
                // On some systems it is like the listener.
                caller.set_nonblocking(false).unwrap();
                caller.set_read_timeout(Some(PATIENCE)).unwrap();
                return caller;
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock && start.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("the hook has called nobody: {error}"),
        }
    }
}

/// Everything it says, up to these letters.
pub fn hear(caller: &mut TcpStream, end: &str) -> String {
    let mut heard = String::new();
    let mut part = [0; 4096];
    while !heard.ends_with(end) {
        let count = caller.read(&mut part).unwrap_or(0);
        assert!(count > 0, "the hook has said only a part: {heard}");
        heard.push_str(std::str::from_utf8(&part[..count]).unwrap());
    }
    heard
}

pub fn is_silent(output: &Output) -> bool {
    output.status.success() && output.stdout.is_empty() && output.stderr.is_empty()
}

pub fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if let Some(found) = look() {
            return found;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{what}");
}

pub struct Service {
    child: Child,
    graceful: bool,
    pub port: u16,
    pub token: String,
    client: reqwest::Client,
}

impl Drop for Service {
    fn drop(&mut self) {
        // An assertion or timeout in an installed-client test must still
        // close the agent process group before its profile is deleted.
        if self.graceful
            && matches!(self.child.try_wait(), Ok(None))
            && let Ok(mut stream) = TcpStream::connect(("127.0.0.1", self.port))
        {
            let _ = write!(
                stream,
                "POST /api/v1/quit HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                self.port, self.token
            );
            let start = Instant::now();
            while start.elapsed() < PATIENCE {
                if matches!(self.child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Service {
    pub fn graceful(mut self) -> Self {
        self.graceful = true;
        self
    }

    pub fn start(home: &Path) -> Self {
        Self::start_with(home, &[])
    }

    /// With other settings around it, such as `HOME`.
    pub fn start_with(home: &Path, settings: &[(&str, &Path)]) -> Self {
        // Another test can take the free port before the program does. The
        // program then ends at once, and is started again with the next one.
        for _ in 0..5 {
            if let Some(service) = Self::try_start(home, settings) {
                return service;
            }
        }
        panic!("the service ends as soon as it starts");
    }

    fn try_start(home: &Path, settings: &[(&str, &Path)]) -> Option<Self> {
        let port = {
            let free = TcpListener::bind("127.0.0.1:0").unwrap();
            free.local_addr().unwrap().port()
        };
        let child = Command::new(programs()[0])
            .args(["serve", "--port", &port.to_string()])
            .env("OWO_GIT_AGENT_HOME", home)
            .env_remove("ANTHROPIC_BASE_URL")
            .envs(settings.iter().copied())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut service = Service {
            graceful: false,
            child,
            port,
            token: String::new(),
            client: reqwest::Client::builder().no_proxy().build().unwrap(),
        };
        // It listens before anybody can use its token, so both are waited for.
        let is_up = wait_for("the service", || {
            if service.child.try_wait().unwrap().is_some() {
                return Some(false);
            }
            let token = std::fs::read_to_string(home.join("token")).ok()?;
            std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
            service.token = token;
            Some(true)
        });
        is_up.then_some(service)
    }

    /// Status and content of the answer.
    pub async fn ask(&self, key: &str, method: Method, path: &str, body: &Value) -> (u16, Value) {
        let request = self.request(key, method, path).json(body);
        Self::answer(request).await
    }

    pub async fn read(&self, key: &str, path: &str) -> (u16, Value) {
        Self::answer(self.request(key, Method::GET, path)).await
    }

    fn request(&self, key: &str, method: Method, path: &str) -> RequestBuilder {
        let url = format!("http://127.0.0.1:{}/api/v1{path}", self.port);
        self.client.request(method, url).bearer_auth(key)
    }

    async fn answer(request: RequestBuilder) -> (u16, Value) {
        let answer = request.send().await.unwrap();
        let status = answer.status().as_u16();
        (status, answer.json().await.unwrap_or_default())
    }

    /// Adds an empty project and returns its id.
    pub async fn add_project(&self, folder: &Path) -> String {
        let made = Command::new("git")
            .args(["init", "-q"])
            .current_dir(folder)
            .status();
        assert!(made.unwrap().success());
        let paths = json!({ "paths": [folder] });
        let added = self.ask(&self.token, Method::POST, "/projects", &paths);
        let (_, added) = added.await;
        added[0]["repo"]["id"].as_str().unwrap().to_owned()
    }

    pub async fn quit(mut self) {
        let end = Self::answer(self.request(&self.token, Method::POST, "/quit")).await;
        assert_eq!(end.0, 204);
        wait_for("the end", || self.child.try_wait().unwrap());
    }
}
