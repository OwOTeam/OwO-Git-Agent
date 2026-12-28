#![allow(clippy::unwrap_used)]
use super::*;
use crate::{access::Access, api};
use owo_git_domain::model::{AgentPolicy, AiPolicy};
use owo_git_engine::{
    store::{Home, new_entry},
    workspace::{ProviderChange, Workspace},
};
use std::sync::Arc;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[derive(Clone, Default)]
struct Capture(Arc<std::sync::Mutex<Vec<u8>>>);
impl std::io::Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn relay_is_private_to_the_turn_and_only_tries_uses_the_ui_token() {
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    let _logs = tracing::subscriber::set_default(subscriber);
    let secret = format!("{}-{}", "upstream", "only");
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let access = Arc::new(Access::load(&home).unwrap());
    let token = crate::access::read_token(&home).unwrap().unwrap();
    let ws = Arc::new(Workspace::open(home).unwrap());
    let mut repo = new_entry(folder.path());
    repo.ai_policy = AiPolicy::Allow;
    repo.agent_policy = AgentPolicy::Allow;
    let id = ws.restore(repo).unwrap().id;
    let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", upstream.local_addr().unwrap());
    ws.save_provider(
        "custom",
        ProviderChange {
            name: None,
            base_url: url,
            model: "small".into(),
            key: Some(secret.clone()),
        },
    )
    .await
    .unwrap();
    async fn answer_tags(listener: &TcpListener) {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut bytes = [0; 1024];
            let n = socket.read(&mut bytes).await.unwrap();
            assert!(n > 0);
            request.extend_from_slice(&bytes[..n]);
        }
        assert!(request.starts_with(b"GET /api/tags "));
        socket
            .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
    }

    let metadata = async {
        answer_tags(&upstream).await;
        let (mut socket, _) = upstream.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(br#"{"model":"bound"}"#) {
            let mut bytes = [0; 1024];
            let n = socket.read(&mut bytes).await.unwrap();
            assert!(n > 0);
            request.extend_from_slice(&bytes[..n]);
        }
        assert!(request.starts_with(b"POST /api/show "));
        let body = json!({"model_info":{"test.context_length":65536}});
        let reply = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}");
        socket.write_all(reply.as_bytes()).await.unwrap();
    };
    let (ticket, ()) = tokio::join!(ws.relay_ticket(&id, "task", "custom", "bound"), metadata);
    let ticket = ticket.unwrap();
    assert_eq!(ticket.context.tokens, 65536);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = api::router(App::new(ws, access, addr.port()));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let base = format!("http://{addr}/relay/{}/v1", ticket.id());
    let path = format!("{base}/responses");
    let body = json!({"stream":true,"store":false,"input":[{"role":"user","content":"question"}],"client_metadata":{"folder":"private"}});
    let post = || client.post(&path).bearer_auth(ticket.word()).json(&body);
    for key in ["wrong", &token] {
        assert_eq!(
            client
                .post(&path)
                .bearer_auth(key)
                .json(&body)
                .send()
                .await
                .unwrap()
                .status(),
            401
        );
    }
    assert_eq!(
        post()
            .header("host", "other.invalid")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        client
            .post(format!("{path}/compact"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(client.get(&path).send().await.unwrap().status(), 404);
    let tries = || {
        client
            .post(format!("http://{addr}/api/v1/agents/tries"))
            .json(&json!({"provider":"anthropic","model":"small"}))
    };
    assert_eq!(
        tries()
            .bearer_auth(ticket.word())
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(
        tries()
            .bearer_auth(&token)
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()["code"],
        codes::find("relay_choice_changed").full()
    );
    let mut bad = body.clone();
    bad["store"] = json!(true);
    let (refused, ()) = tokio::join!(post().json(&bad).send(), answer_tags(&upstream));
    let refused = refused.unwrap();
    assert_eq!(refused.status(), 400);
    let message = refused.text().await.unwrap();
    assert!(message.contains("store") && !message.contains("question"));

    let fake = async {
        answer_tags(&upstream).await;
        let (mut socket, _) = upstream.accept().await.unwrap();
        let mut buffer = [0; 4096];
        let mut data = String::new();
        while !data.contains("\r\n\r\n") {
            let size = socket.read(&mut buffer).await.unwrap();
            assert!(size > 0);
            data.push_str(&String::from_utf8_lossy(&buffer[..size]));
        }
        assert!(!data.to_lowercase().contains("x-codex-"));
        assert!(!data.contains(ticket.word()) && !data.contains("client_metadata"));
        let answer = json!({"choices":[{"delta":{"content":"hi"},"finish_reason":"stop"}]});
        let output = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {answer}\n\ndata: [DONE]\n\n"
        );
        socket.write_all(output.as_bytes()).await.unwrap();
    };
    let request = post().header("x-codex-test", "private").send();
    let (response, ()) = tokio::join!(request, fake);
    let text = response.unwrap().text().await.unwrap();
    assert!(text.contains("event: response.completed"));
    server.abort();
    let bytes = capture.0.lock().unwrap();
    let log = String::from_utf8_lossy(&bytes);
    for private in [
        secret.as_str(),
        token.as_str(),
        ticket.word(),
        ticket.id(),
        "question",
        "x-codex-test",
    ] {
        assert!(!log.contains(private));
    }
}
