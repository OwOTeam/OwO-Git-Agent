use super::*;
use owo_git_engine::workspace::ToolAbility;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::test]
async fn unavailable_is_retried_but_no_is_cached() {
    let fake = fake_replies(vec![
        (429, SSE, String::new()),
        (200, SSE, stream_of(&chat_reply("hello"))),
    ])
    .await;
    let test = Test::new("custom", &fake.url, AiPolicy::LocalOnly).await;
    for answer in [ToolAbility::Unavailable, ToolAbility::No, ToolAbility::No] {
        assert_eq!(
            test.workspace
                .tries_tools("custom", "m")
                .await
                .unwrap()
                .result,
            answer
        );
    }
    assert_eq!(
        test.workspace
            .tries_tools("anthropic", "m")
            .await
            .unwrap()
            .result,
        ToolAbility::Unsupported
    );
    assert_eq!(fake.requests.lock().unwrap().len(), 2);
    assert_eq!(test.bills().len(), 2);
}

/// Ollama answers like this for a model without tools. It must not bar the
/// model for a day: another version can have the same name.
#[tokio::test]
async fn a_refused_request_can_be_tried_again() {
    let refused = r#"{"error":"m does not support tools"}"#;
    let fake = fake_replies(vec![(400, "application/json", refused.to_owned())]).await;
    let test = Test::new("custom", &fake.url, AiPolicy::LocalOnly).await;
    let trial = test.workspace.tries_tools("custom", "m").await.unwrap();
    assert_eq!(trial.result, ToolAbility::No);
    assert_eq!(trial.reason, Some("ai_bad_request"));
}

#[tokio::test]
async fn echo_round_trip_uses_the_same_protocol_and_counts_only_two_requests() {
    for provider in ["openai", "custom"] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let test = Test::new(provider, &url, AiPolicy::Allow).await;
        let serve = async {
            answer_context(&listener).await;
            let mut word = String::new();
            for turn in 1..=2 {
                metadata::answer_tags(&listener).await;
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut data = Vec::new();
                let body = loop {
                    let mut buffer = [0; 4096];
                    let count = socket.read(&mut buffer).await.unwrap();
                    assert!(count > 0);
                    data.extend_from_slice(&buffer[..count]);
                    if let Some((_, body)) = String::from_utf8_lossy(&data).split_once("\r\n\r\n")
                        && let Ok(body) = serde_json::from_str::<Value>(body)
                    {
                        break body;
                    }
                };
                assert!(!body.to_string().contains(&test.id));
                let chat = provider == "custom";
                assert_eq!(
                    body[if chat {
                        "max_tokens"
                    } else {
                        "max_output_tokens"
                    }],
                    128
                );
                let events = if turn == 1 {
                    let prompt = if chat {
                        &body["messages"][0]["content"]
                    } else {
                        &body["input"][0]["content"][0]["text"]
                    };
                    word = prompt
                        .as_str()
                        .unwrap()
                        .split_once("with word ")
                        .unwrap()
                        .1
                        .split_once('.')
                        .unwrap()
                        .0
                        .into();
                    let args = json!({"word":word}).to_string();
                    if chat {
                        vec![
                            json!({"choices":[{"delta":{"reasoning_content":"think","tool_calls":[{
                            "index":0,"id":"one","function":{"name":"echo","arguments":args}}]},"finish_reason":"tool_calls"}]}),
                        ]
                    } else {
                        native(&[
                            json!({"type":"function_call","call_id":"one","name":"echo","arguments":args}),
                        ])
                    }
                } else if chat {
                    assert_eq!(body["messages"][1]["reasoning_content"], "think");
                    assert_eq!(body["messages"][2]["tool_call_id"], "one");
                    assert_eq!(body["messages"][2]["content"], word);
                    chat_reply(&word)
                } else {
                    assert_eq!(body["input"][2]["call_id"], "one");
                    assert_eq!(body["input"][2]["output"], word);
                    native(&[
                        json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":word}]}),
                    ])
                };
                let body = stream_of(&events);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {SSE}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket
                    .write_all(format!("{head}{body}").as_bytes())
                    .await
                    .unwrap();
            }
        };
        let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
            tokio::join!(test.workspace.tries_tools(provider, "m"), serve)
        })
        .await
        .unwrap();
        let trial = result.unwrap();
        assert_eq!(trial.result, ToolAbility::Yes);
        assert!(trial.context.known);
        assert_eq!(trial.context.tokens, 8192);
        assert_eq!(trial.warnings, ["small_context"]);
        assert_eq!(
            test.workspace.tries_tools(provider, "m").await.unwrap(),
            trial
        );
        let bills = test.bills();
        assert_eq!(bills.len(), 2);
        assert!(
            bills
                .iter()
                .all(|b| b.feature == Feature::Test && b.project.is_empty())
        );
    }
}
