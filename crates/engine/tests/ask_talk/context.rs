use super::*;

fn records(it: &Fixture, compact: bool, missing: bool) {
    let mut claude = turn(40, "Original");
    let event =
        |kind: &str, payload: Value| json!({"timestamp":ago(20),"type":kind,"payload":payload});
    let tokens = |total: u64, last: Value| {
        event(
            "event_msg",
            json!({
                "type":"token_count","info":{"total_token_usage":{"input_tokens":total,"output_tokens":500},
                "last_token_usage":last}
            }),
        )
    };
    let mut codex = vec![
        event("session_meta", json!({"id":"one","cwd":it.repo.path})),
        event(
            "response_item",
            json!({"type":"message","role":"user","content":[{"type":"input_text","text":"Earlier"}]}),
        ),
        tokens(9000, json!({"input_tokens":9000,"output_tokens":400})),
    ];
    if compact {
        claude.push(json!({"type":"system","subtype":"compact_boundary","timestamp":ago(25)}));
        claude.push(
            json!({"type":"user","isCompactSummary":true,"timestamp":ago(25),
            "message":{"content":"Summary"}}),
        );
        codex.push(event("compacted", json!({"message":"Summary"})));
    }
    if !compact || !missing {
        let mut last = turn(20, "Another");
        last[1]["message"]["usage"] = if missing {
            Value::Null
        } else {
            json!({"input_tokens":23,"cache_read_input_tokens":50,"cache_creation_input_tokens":13,
                "cache_creation":{"ephemeral_5m_input_tokens":8,"ephemeral_1h_input_tokens":5},
                "output_tokens":400})
        };
        claude.extend(last);
        let last = if missing {
            json!({"output_tokens":400})
        } else {
            json!({"input_tokens":107,"cached_input_tokens":60,
                "cache_write_input_tokens":12,"output_tokens":400})
        };
        // Same timestamp as the first report. Only file order distinguishes them.
        codex.push(tokens(9107, last));
    }
    it.claude("one", "Title", &claude);
    it.write(Path::new("codex/sessions/one.jsonl"), &codex);
}

#[tokio::test]
async fn the_list_prompt_and_saved_question_use_the_same_last_input() {
    for compact in [false, true] {
        for missing in [false, true] {
            let it = setup().await;
            records(&it, compact, missing);
            let result = finish(it.call(&it.repo.path, "talks", json!({})))
                .await
                .unwrap();
            let list: Value = serde_json::from_str(result.split_once('\n').unwrap().1).unwrap();
            for (agent, input) in [("claude", 86), ("codex", 107)] {
                let shown = list["talks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["agent"] == agent && row["id"] == "one")
                    .unwrap();
                let expected = json!((!missing).then_some(input));
                assert_eq!(shown.get("context_tokens"), Some(&expected));
                let call = it.ask(agent, "Missing detail");
                let pending = it.pending().await;
                assert_eq!(json!(pending.ask).get("talk_tokens"), Some(&expected));
                it.workspace
                    .answer_read(&pending.id, ReadDecision::Once)
                    .unwrap();
                finish(call).await.unwrap();
                assert_eq!(it.history()["asks"][0].get("talk_tokens"), Some(&expected));
                let disk: Value =
                    serde_json::from_slice(&fs::read(it.history_file()).unwrap()).unwrap();
                assert_eq!(
                    disk["content"]["asks"][0].get("talk_tokens"),
                    Some(&expected)
                );
            }
        }
    }
}

#[tokio::test]
async fn old_questions_have_no_estimate_and_reading_history_never_recalculates_it() {
    let it = setup().await;
    it.subscribed().await;
    finish(it.ask("claude", "Before")).await.unwrap();
    let file = it.history_file();
    let mut disk: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let one = disk["content"]["asks"][0].as_object_mut().unwrap();
    assert_eq!(one.remove("talk_tokens"), Some(json!(10)));
    records(&it, true, false);
    assert_eq!(it.history()["asks"][0]["talk_tokens"], 10);
    fs::write(&file, disk.to_string()).unwrap();
    let service = Workspace::open_service(Home::isolated_in(it.home.path())).unwrap();
    let history = json!(service.asks(&it.id).unwrap());
    assert_eq!(history["asks"][0].get("talk_tokens"), Some(&Value::Null));
    assert_eq!(history["left_this_hour"], 9);
}
