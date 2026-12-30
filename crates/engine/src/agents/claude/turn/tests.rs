use super::*;

#[test]
fn follows_a_turn() {
    let mut run = Run::default();
    let init = json!({ "type": "system", "subtype": "init", "session_id": "s" });
    assert_eq!(run.read(&init), [Event::Known("s".into())]);
    // It comes again with every turn.
    assert!(run.read(&init).is_empty());
    let message = json!({ "type": "assistant", "message": { "content": [
        { "type": "thinking", "thinking": "hm" },
        { "type": "text", "text": "I look." },
        { "type": "tool_use", "id": "t", "name": "Read", "input": { "file_path": "/a.rs" } },
    ] } });
    assert_eq!(
        run.read(&message),
        [
            Event::Text("I look.".into()),
            Event::Tool {
                id: "t".into(),
                name: "Read".into(),
                about: "/a.rs".into(),
                display: None,
            }
        ]
    );
    let back = json!({ "type": "user", "message": { "content": [
        { "type": "tool_result", "tool_use_id": "t", "is_error": true, "content": "no" }] } });
    assert_eq!(
        run.read(&back),
        [Event::ToolEnded {
            id: "t".into(),
            outcome: Outcome::Failed,
            output: None,
        }]
    );
    let mut helper = message.clone();
    helper["parent_tool_use_id"] = json!("t");
    assert!(run.read(&helper).is_empty());
}

#[test]
fn does_not_work_with_another_model_than_the_chosen_one() {
    let init = |model: &str| json!({ "type": "system", "subtype": "init", "session_id": "s", "model": model });
    let works = |model: &str| {
        Event::Works(AgentModel {
            model: Some(model.into()),
            effort: None,
        })
    };
    let mut run = Run::new(Counter::default(), Some("opus".into()), false);
    let events = run.read(&init("claude-opus-5-6"));
    assert_eq!(events, [Event::Known("s".into()), works("claude-opus-5-6")]);
    assert!(!run.is_over);
    // Another one takes over later, which is shown and goes on.
    let said =
        json!({ "type": "assistant", "message": { "model": "claude-sonnet-5-6", "content": [] } });
    assert_eq!(run.read(&said), [works("claude-sonnet-5-6")]);
    assert!(!run.is_over);

    let mut run = Run::new(Counter::default(), Some("opus".into()), false);
    let events = run.read(&init("claude-sonnet-5-6"));
    assert!(run.is_over);
    assert_eq!(
        events[2],
        Event::Ended(End::failed(
            "agent_model_refused",
            "opus → claude-sonnet-5-6"
        ))
    );
}

#[test]
fn says_that_the_model_does_not_exist() {
    let mut run = Run::default();
    run.read(&json!({ "type": "assistant", "error": "model_not_found",
        "message": { "model": "<synthetic>", "content": [] } }));
    let end = json!({ "type": "result", "subtype": "success", "is_error": true, "result": "no such model" });
    assert_eq!(
        run.read(&end),
        [Event::Ended(End::failed(
            "agent_model_refused",
            "no such model"
        ))]
    );
}

#[test]
fn counts_each_turn_once() {
    let mut run = Run::default();
    let result = |input: u64| {
        json!({ "type": "result", "subtype": "success", "is_error": false,
            "modelUsage": { "m": { "inputTokens": input, "outputTokens": 1,
                "cacheReadInputTokens": 0, "cacheCreationInputTokens": 0 } } })
    };
    let input = |events: &[Event]| match &events[0] {
        Event::Used(used) => used.tokens.input,
        _ => 0,
    };
    assert_eq!(input(&run.read(&result(100))), 100);
    assert_eq!(input(&run.read(&result(130))), 30);
    let mut routed = Run::routed(Some("claude-test".into()));
    assert!(!routed.is_asking);
    let mut missing = Run::routed(None);
    assert_eq!(
        missing.read(&result(130)),
        [Event::Ended(End::failed("agent_failed", ""))]
    );
    routed.read(
        &json!({"type":"system","subtype":"init","permissionMode":"default","model":"claude-test"}),
    );
    assert_eq!(routed.read(&result(130)), [Event::Ended(End::Done)]);
    // Nothing was used, so there is only the end.
    assert_eq!(run.read(&result(130)), [Event::Ended(End::Done)]);
}

#[test]
fn tells_a_stop_from_a_failure() {
    let mut run = Run {
        stopping: true,
        ..Run::default()
    };
    let cut = json!({ "type": "result", "subtype": "error_during_execution", "is_error": true });
    assert_eq!(run.read(&cut), [Event::Ended(End::Stopped)]);
    assert_eq!(
        run.read(&cut),
        [Event::Ended(End::failed(
            "agent_failed",
            "error_during_execution"
        ))]
    );
    let retry = |attempt: u64, status: Value| json!({ "type": "system", "subtype": "api_retry", "attempt": attempt, "error_status": status });
    assert!(run.read(&retry(1, Value::Null)).is_empty());
    assert!(run.read(&retry(5, json!(529))).is_empty());
    assert_eq!(
        run.read(&retry(3, Value::Null)),
        [Event::Ended(End::failed("agent_unreachable", ""))]
    );
}

#[tokio::test]
async fn a_turn_that_fails_without_numbers_was_not_free() {
    let mut run = Run::default();
    let said = json!({ "type": "assistant", "message": { "model": "claude-test", "content": [] } });
    run.counter.see_who_pays(&said).await;
    run.read(&said);
    let failed = json!({ "type": "result", "subtype": "error_during_execution", "is_error": true });
    let events = run.read(&failed);
    let [Event::Used(used), Event::Ended(End::Failed { .. })] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!((&*used.model, used.cost), ("claude-test", None));
    assert_eq!(used.tokens, Default::default());
}

#[test]
fn routed_init_must_confirm_default_permissions() {
    for mode in [
        Value::Null,
        json!("plan"),
        json!("bypassPermissions"),
        json!("acceptEdits"),
    ] {
        let mut run = Run::routed(None);
        assert!(matches!(
            run.read(&json!({"type":"system","subtype":"init","permissionMode":mode}))
                .as_slice(),
            [Event::Ended(End::Failed { .. })]
        ));
    }
}
