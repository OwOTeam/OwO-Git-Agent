//! Receives the browser after the sign-in. Only this computer can reach it,
//! and only for this one answer.

use std::collections::HashMap;
use std::time::Duration;

use owo_git_domain::model::Language;
use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use crate::error::Result;

pub const PATH: &str = "/auth/callback";
const MOST_BYTES: usize = 32 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);

pub struct Listener(TcpListener);

/// The values in the address.
pub struct Callback(HashMap<String, String>);

impl Callback {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }
}

impl Listener {
    pub async fn open() -> Result<(Self, u16)> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        Ok((Listener(listener), port))
    }

    /// Waits for the answer that belongs to the attempt. Everything else is
    /// turned away. Browsers also open connections in advance and say nothing on
    /// them, so one must not keep the others waiting.
    pub async fn wait(&self, is_answer: impl Fn(&Callback) -> bool) -> Result<(Callback, Page)> {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                accepted = self.0.accept() => {
                    let mut page = Page(accepted?.0);
                    connections.spawn(async move {
                        let read = tokio::time::timeout(TIMEOUT, page.read()).await;
                        (read.ok().flatten(), page)
                    });
                }
                Some(Ok((callback, mut page))) = connections.join_next() => match callback {
                    Some(callback) if is_answer(&callback) => return Ok((callback, page)),
                    _ => page.write("404 Not Found", "").await,
                }
            }
        }
    }
}

/// The page the browser waits for.
pub struct Page(TcpStream);

impl Page {
    async fn read(&mut self) -> Option<Callback> {
        let mut head = Vec::new();
        while !head.windows(4).any(|end| end == b"\r\n\r\n") {
            let mut part = [0; 4096];
            let count = self.0.read(&mut part).await.ok()?;
            head.extend_from_slice(&part[..count]);
            if count == 0 || head.len() > MOST_BYTES {
                return None;
            }
        }
        let head = String::from_utf8_lossy(&head);
        let mut words = head.lines().next()?.split(' ');
        let (method, target) = (words.next()?, words.next()?);
        let url = Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
        (method == "GET" && url.path() == PATH)
            .then(|| Callback(url.query_pairs().into_owned().collect()))
    }

    pub async fn say(mut self, done: bool, language: Language) {
        let text = match (language, done) {
            (Language::Chinese, true) => "登录好了。可以关掉这个页面，回到 OwO! Git Agent。",
            (Language::Chinese, false) => "没有登录成功。回到 OwO! Git Agent 可以看到原因。",
            (Language::German, true) => {
                "Die Anmeldung hat geklappt. Du kannst diese Seite schließen und zu OwO! Git Agent zurückkehren."
            }
            (Language::German, false) => {
                "Die Anmeldung hat nicht geklappt. OwO! Git Agent zeigt, woran es lag."
            }
            (Language::English, true) => {
                "You are signed in. You can close this page and go back to OwO! Git Agent."
            }
            (Language::English, false) => {
                "The sign-in did not work. OwO! Git Agent shows the reason."
            }
        };
        let page = format!(
            "<!doctype html><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"light dark\">\
             <title>OwO! Git Agent</title><p>{text}</p>"
        );
        self.write("200 OK", &page).await;
    }

    async fn write(&mut self, status: &str, page: &str) {
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
             Content-Security-Policy: default-src 'none'\r\nConnection: close\r\n\r\n{page}",
            page.len()
        );
        // If the browser has gone, nobody reads it.
        let _ = self.0.write_all(answer.as_bytes()).await;
        let _ = self.0.shutdown().await;
    }
}
