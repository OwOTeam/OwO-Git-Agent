//! A small local server that pretends to be GitHub.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub struct Answer {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
}

pub fn answer(status: u16, body: Value) -> Answer {
    Answer {
        status,
        headers: Vec::new(),
        body: body.to_string(),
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
                let mut head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\n", body.len());
                for (name, value) in headers {
                    head.push_str(&format!("{name}: {value}\r\n"));
                }
                let whole = format!("{head}connection: close\r\n\r\n{body}");
                let _ = socket.write_all(whole.as_bytes()).await;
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
