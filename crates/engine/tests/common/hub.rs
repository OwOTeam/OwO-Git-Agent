//! A small local server that pretends to be GitHub.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::TestRepo;

pub struct Answer {
    /// With 0, the connection ends without an answer.
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

pub fn answer(status: u16, body: Value) -> Answer {
    Answer {
        status,
        headers: Vec::new(),
        body: body.to_string().into(),
    }
}

/// Answers with a function of the request and remembers what it was asked.
pub struct FakeHub {
    pub url: String,
    seen: Arc<Mutex<Vec<String>>>,
}

impl FakeHub {
    /// `reply` gets the first line, such as `GET /user`, the body, and the
    /// address of this server.
    pub async fn start(reply: impl Fn(&str, &str, &str) -> Answer + Send + 'static) -> Self {
        Self::start_delaying("", Duration::ZERO, reply).await
    }

    /// Waits before answering one kind of request to simulate a timeout.
    pub async fn start_delaying(
        delayed: &'static str,
        delay: Duration,
        reply: impl Fn(&str, &str, &str) -> Answer + Send + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let (log, own) = (Arc::clone(&seen), url.clone());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut data = Vec::new();
                let mut buffer = [0; 8192];
                while !is_complete(&data) {
                    match socket.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(count) => data.extend_from_slice(&buffer[..count]),
                    }
                }
                let request = String::from_utf8_lossy(&data).into_owned();
                let (head, body) = request.split_once("\r\n\r\n").unwrap_or((&request, ""));
                let line = head.lines().next().unwrap_or_default();
                let line = line.trim_end_matches(" HTTP/1.1");
                let Answer {
                    status,
                    headers,
                    body,
                } = reply(line, body, &own);
                log.lock().unwrap().push(request.clone());
                if status == 0 {
                    continue;
                }
                let mut head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\n", body.len());
                for (name, value) in headers {
                    head.push_str(&format!("{name}: {value}\r\n"));
                }
                head.push_str("connection: close\r\n\r\n");
                let whole = [head.into_bytes(), body].concat();
                if line == delayed {
                    tokio::spawn(async move {
                        tokio::time::sleep(delay).await;
                        let _ = socket.write_all(&whole).await;
                    });
                } else {
                    let _ = socket.write_all(&whole).await;
                }
            }
        });
        FakeHub { url, seen }
    }

    /// Requests that begin like this, with head and body.
    pub fn asked(&self, start: &str) -> Vec<String> {
        let seen = self.seen.lock().unwrap();
        let found = seen.iter().filter(|text| text.starts_with(start));
        found.cloned().collect()
    }
}

fn is_complete(data: &[u8]) -> bool {
    let text = String::from_utf8_lossy(data);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let length = head.lines().find_map(|line| {
        let line = line.to_lowercase();
        line.strip_prefix("content-length:")?.trim().parse().ok()
    });
    body.len() >= length.unwrap_or(0)
}

/// A project in a program that is signed in to `hub`.
pub async fn open(hub: &FakeHub, repo: &TestRepo) -> (TempDir, Workspace, String) {
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_github(&hub.url, None);
    workspace.save_github_token("good").await.unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    (folder, workspace, id)
}

pub fn not_found() -> Answer {
    answer(404, json!({ "message": "Not Found" }))
}
