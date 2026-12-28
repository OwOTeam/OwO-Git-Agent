use super::*;

async fn fails_without_calls(provider: &str, events: &[Value]) {
    let fake = fake_stream(events).await;
    let test = Test::new(provider, &fake.url, AiPolicy::Allow).await;
    let (events, error) = test.send(&test.ticket(provider).await, request()).await;
    assert!(error.is_some());
    assert_eq!(events.last().unwrap()["type"], "response.failed");
    assert!(
        !events
            .iter()
            .any(|e| e["type"] == "response.completed" || e["item"]["type"] == "function_call")
    );
}

#[tokio::test]
async fn native_final_output_must_match_each_finished_item_at_its_index() {
    let text = json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":"done"}]});
    for (index, output) in [
        (1, json!([text])),
        (0, json!([])),
        (0, json!([call("a", "{}"), text])),
        (0, json!([call("b", "{}")])),
        (0, json!([call("a", r#"{"x":1}"#)])),
    ] {
        let mut events = native(&[call("a", "{}")]);
        events[1]["output_index"] = json!(index);
        events[2]["output_index"] = json!(index);
        events[3]["response"]["output"] = output;
        fails_without_calls("openai", &events).await;
    }
    let mut events = native(&[call("a", "{}")]);
    events[3]["response"]["output"] = json!([call("a", "{}")]);
    events.remove(2);
    fails_without_calls("openai", &events).await;
}

#[tokio::test]
async fn stop_with_complete_tool_arguments_is_valid() {
    let mut reply = calls();
    reply[1]["choices"][0]["finish_reason"] = json!("stop");
    let fake = fake_stream(&reply).await;
    let test = Test::new("custom", &fake.url, AiPolicy::Allow).await;
    let (events, error) = test.send(&test.ticket("custom").await, request()).await;
    assert_eq!(error, None);
    let last = events.last().unwrap();
    assert_eq!(last["type"], "response.completed");
    assert_eq!(last["response"]["output"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn stop_with_broken_arguments_or_an_unsuccessful_finish_releases_nothing() {
    for reason in [
        json!("length"),
        json!("content_filter"),
        Value::Null,
        json!("stop"),
    ] {
        let mut reply = calls();
        if reason == "stop" {
            reply[1]["choices"][0]["delta"]["tool_calls"][0]["function"]["arguments"] = json!("?");
        }
        reply[1]["choices"][0]["finish_reason"] = reason;
        fails_without_calls("custom", &reply).await;
    }
}

fn history() -> Value {
    let mut next = request();
    next["input"].as_array_mut().unwrap().extend([
        call("a", r#"{"x":1}"#),
        call("b", r#"{"x":2}"#),
        json!({"type":"function_call_output","call_id":"a","output":"ok"}),
        json!({"type":"function_call_output","call_id":"b","output":"ok"}),
    ]);
    next
}

#[tokio::test]
async fn thoughts_require_the_whole_batch_and_the_same_history() {
    for changed in ["arguments", "history", "compaction"] {
        let mut second = calls();
        for part in &mut second[..2] {
            part["choices"][0]["delta"]
                .as_object_mut()
                .unwrap()
                .remove("reasoning_content");
        }
        let fake = fake_replies(vec![
            (200, SSE, stream_of(&calls())),
            (
                200,
                SSE,
                stream_of(&if changed == "compaction" {
                    second
                } else {
                    chat_reply("ok")
                }),
            ),
            (200, SSE, stream_of(&chat_reply("done"))),
        ])
        .await;
        let test = Test::new("deepseek", &fake.url, AiPolicy::Allow).await;
        let ticket = test.ticket("deepseek").await;
        assert!(test.send(&ticket, request()).await.1.is_none());
        let mut next = history();
        match changed {
            "arguments" => next["input"][3]["arguments"] = json!("{}"),
            "history" => next["input"][1]["content"] = json!("another"),
            _ => next = request(),
        }
        for body in [next, history()] {
            assert!(test.send(&ticket, body).await.1.is_none());
            assert!(!fake.last_request().1.to_string().contains("think again"));
        }
    }
}

fn change(url: &str, key: Option<String>) -> ProviderChange {
    ProviderChange {
        name: None,
        base_url: url.into(),
        model: "bound".into(),
        key,
    }
}

#[tokio::test]
async fn replacing_url_and_key_rolls_back_either_write_on_failure() {
    let old = fake_stream(&chat_reply("ok")).await;
    let new = fake_stream(&chat_reply("ok")).await;
    let test = Test::new("custom", &old.url, AiPolicy::Allow).await;
    let ws = &test.workspace;
    let ticket = test.ticket("custom").await;
    let replacement = format!("{}-next", secret());
    for name in ["keys.json", "providers.json"] {
        let path = ws.home().config.join(name);
        let saved = path.with_extension("saved");
        std::fs::rename(&path, &saved).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(
            ws.save_provider("custom", change(&new.url, Some(replacement.clone())))
                .await
                .is_err()
        );
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(saved, path).unwrap();
        assert!(test.send(&ticket, request()).await.1.is_none());
        let header = old.last_request().0;
        assert!(header.contains(&secret()) && !header.contains(&replacement));
        assert!(new.requests.lock().unwrap().is_empty());
    }
    ws.save_provider("custom", change(&new.url, Some(replacement.clone())))
        .await
        .unwrap();
    assert!(ws.relay_access(ticket.id(), ticket.word()).is_err());
    assert!(
        test.send(&test.ticket("custom").await, request())
            .await
            .1
            .is_none()
    );
    assert!(new.last_request().0.contains(&replacement));
    ws.save_provider("custom", change(&old.url, None))
        .await
        .unwrap();
    assert!(
        test.send(&test.ticket("custom").await, request())
            .await
            .1
            .is_none()
    );
    assert!(old.last_request().0.contains(&replacement));
}
