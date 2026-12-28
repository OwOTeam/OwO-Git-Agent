//! A small local server that pretends to be a model.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

type Routes = Arc<Mutex<HashMap<String, (u16, Value)>>>;

/// Answers every request with the same text and remembers what it received.
pub struct FakeServer {
    pub url: String,
    pub requests: Arc<Mutex<Vec<String>>>,
    /// What Ollama says about its models. Nobody counts these requests.
    pub list: Arc<Mutex<Value>>,
    pub metadata: Arc<Mutex<Vec<String>>>,
    pub routes: Routes,
}

impl FakeServer {
    pub async fn start(status: u16, content_type: &'static str, body: String) -> Self {
        FakeServer::in_turn(vec![(status, content_type, body)]).await
    }

    /// One answer after the other. The last one is repeated.
    pub async fn in_turn(answers: Vec<(u16, &'static str, String)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let list = Arc::new(Mutex::new(json!({ "models": [] })));
        let known = Arc::clone(&list);
        let routes = Routes::default();
        let replies = routes.clone();
        let metadata = Arc::new(Mutex::new(Vec::new()));
        let lookups = metadata.clone();
        tokio::spawn(async move {
            let mut turn = 0;
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut data = Vec::new();
                let mut buffer = [0; 4096];
                while !is_complete(&data) {
                    match socket.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(count) => data.extend_from_slice(&buffer[..count]),
                    }
                }
                let request = String::from_utf8_lossy(&data).into_owned();
                let models;
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let reply = replies.lock().unwrap().get(path).cloned();
                let (status, content_type, body) = if let Some((status, value)) = reply {
                    lookups.lock().unwrap().push(request);
                    models = (status, "application/json", value.to_string());
                    &models
                } else if request.starts_with("GET /api/tags ") {
                    models = (200, "application/json", known.lock().unwrap().to_string());
                    &models
                } else {
                    seen.lock().unwrap().push(request);
                    turn += 1;
                    &answers[(turn - 1).min(answers.len() - 1)]
                };
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(format!("{head}{body}").as_bytes()).await;
            }
        });
        FakeServer {
            url,
            requests,
            list,
            routes,
            metadata,
        }
    }

    pub async fn streaming(events: &[Value]) -> Self {
        FakeServer::start(200, "text/event-stream", stream_of(events)).await
    }

    /// The body of a request, counted from zero.
    pub fn body(&self, index: usize) -> Value {
        let request = self.requests.lock().unwrap()[index].clone();
        let (_, body) = request.split_once("\r\n\r\n").unwrap();
        serde_json::from_str(body).unwrap_or_default()
    }

    pub fn last_request(&self) -> (String, Value) {
        let request = self.requests.lock().unwrap().last().unwrap().clone();
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        (
            head.to_lowercase(),
            serde_json::from_str(body).unwrap_or_default(),
        )
    }
}

pub fn stream_of(events: &[Value]) -> String {
    let mut body = String::new();
    for event in events {
        if let Some(kind) = event["type"].as_str() {
            body.push_str(&format!("event: {kind}\n"));
        }
        body.push_str(&format!("data: {event}\n\n"));
    }
    body.push_str("data: [DONE]\n\n");
    body
}

fn is_complete(data: &[u8]) -> bool {
    let text = String::from_utf8_lossy(data);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let length = head.lines().find_map(|line| {
        line.to_lowercase()
            .strip_prefix("content-length:")
            .map(|n| n.trim().parse::<usize>().unwrap())
    });
    body.len() >= length.unwrap_or(0)
}

pub fn chat_reply(text: &str) -> Vec<Value> {
    vec![
        json!({ "choices": [{ "delta": { "reasoning_content": "hm" } }] }),
        json!({ "choices": [{ "delta": { "content": text } }] }),
        json!({ "choices": [{ "delta": {}, "finish_reason": "stop" }] }),
    ]
}
