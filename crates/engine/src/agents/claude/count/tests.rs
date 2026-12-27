use super::*;

/// The totals of one model, as Claude Code writes them.
fn sum(input: u64, output: u64, dollars: f64) -> Value {
    json!({ "inputTokens": input, "outputTokens": output, "cacheReadInputTokens": 0,
        "cacheCreationInputTokens": 0, "costUSD": dollars })
}

/// What Claude Code says about the numbers it begins with.
fn answer(session: Value) -> Value {
    json!({ "type": "control_response", "response": { "subtype": "success",
        "request_id": "before", "response": { "session": session } } })
}

/// New tokens, those that came back, and what they cost.
fn told(events: &[Event]) -> Vec<(u64, u64, Option<u64>)> {
    let of = |event: &Event| match event {
        Event::Used(used) => (used.tokens.input, used.tokens.output, used.cost),
        _ => panic!("{event:?}"),
    };
    events.iter().map(of).collect()
}

/// Somebody has worked, and that is all that is known.
const UNKNOWN: (u64, u64, Option<u64>) = (0, 0, None);

fn with_a_key() -> Counter {
    Counter {
        paid: Some(Paid::Key),
        ..Counter::default()
    }
}

async fn says(counter: &mut Counter, model: &str) {
    let message = json!({ "type": "assistant", "message": { "model": model } });
    counter.see_who_pays(&message).await;
}

#[tokio::test]
async fn only_what_a_key_paid_has_a_cost() {
    async fn used(source: &str, gateway: bool, more: Value) -> (Option<Paid>, Option<u64>) {
        let mut counter = Counter {
            gateway,
            ..Counter::default()
        };
        let init = json!({ "type": "system", "subtype": "init", "apiKeySource": source });
        counter.see_who_pays(&init).await;
        let mut found = Vec::new();
        for cost in [0.25, 0.75] {
            let output = (cost * 100.0) as u64;
            let mut usage = sum(0, output, cost);
            for (name, value) in more.as_object().unwrap() {
                usage[name] = value.clone();
            }
            let result = json!({ "type": "result", "modelUsage": { "m": usage } });
            counter.see_who_pays(&result).await;
            found = counter.count(&result["modelUsage"]);
        }
        match &found[0] {
            Event::Used(used) => (used.paid, used.cost),
            _ => panic!("{found:?}"),
        }
    }
    let key = "ANTHROPIC_API_KEY";
    let cost = Some(500_000_000);
    assert_eq!(used(key, false, json!({})).await, (Some(Paid::Key), cost));
    let named = json!({ "provider": "firstParty", "costBasis": "list" });
    assert_eq!(used(key, false, named).await, (Some(Paid::Key), cost));
    let unknown = json!({ "costBasis": "unknown" });
    assert_eq!(used(key, false, unknown).await, (Some(Paid::Key), None));
    let cloud = json!({ "provider": "bedrock" });
    assert_eq!(used(key, false, cloud).await, (None, None));
    assert_eq!(used(key, true, json!({})).await, (None, None));
    // Nobody can be asked here, and what is not known is not free.
    assert_eq!(used("none", false, json!({})).await, (None, None));
    assert_eq!(used("something new", false, json!({})).await, (None, None));
}

/// With a subscription, unless the message says something else.
async fn hear(counter: &mut Counter, message: Value) {
    if message["subtype"] == "init" {
        counter.paid = Some(Paid::Plan);
    } else {
        counter.see_who_pays(&message).await;
    }
}

fn paid(events: &[Event]) -> Vec<Option<Paid>> {
    let of = |event: &Event| match event {
        Event::Used(used) => used.paid,
        _ => panic!("{event:?}"),
    };
    events.iter().map(of).collect()
}

#[tokio::test]
async fn beyond_the_subscription_credits_pay() {
    let mut counter = Counter {
        payer: Payer::new(Some(false)),
        ..Counter::default()
    };
    let limits = |beyond: bool| json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "allowed", "isUsingOverage": beyond } });
    hear(&mut counter, json!({ "subtype": "init" })).await;
    let used = |output: u64| json!({ "m": sum(0, output, 0.1) });
    assert_eq!(paid(&counter.count(&used(1))), [Some(Paid::Plan)]);
    // It began and ended within one turn.
    hear(&mut counter, limits(true)).await;
    hear(&mut counter, limits(false)).await;
    assert_eq!(paid(&counter.count(&used(2))), [None]);
    assert_eq!(paid(&counter.count(&used(3))), [Some(Paid::Plan)]);
    // It goes on, although nobody says it again.
    hear(&mut counter, limits(true)).await;
    assert_eq!(paid(&counter.count(&used(4))), [None]);
    let after = counter.count(&json!({ "m": sum(0, 5, 0.35) }));
    assert_eq!(paid(&after), [Some(Paid::Credits)]);
    let Event::Used(used) = &after[0] else {
        panic!("{after:?}");
    };
    assert_eq!(used.cost, Some(250_000_000));
}

#[tokio::test]
async fn what_was_used_in_a_terminal_belongs_to_no_turn() {
    let before = answer(json!({ "model_usage": { "m": sum(50_000, 1, 0.1) } }));
    // Every turn is a process of its own, and each of them begins there.
    for _ in 0..2 {
        let mut counter = with_a_key();
        counter.question();
        assert!(counter.begins_at(&before));
        // A helper with a model of its own did not work in the terminal.
        let now = json!({ "m": sum(60_000, 4, 0.12), "other": sum(7, 1, 0.01) });
        let expected = [(10_000, 3, Some(20_000_000)), (7, 1, Some(10_000_000))];
        assert_eq!(told(&counter.count(&now)), expected);
    }
    // Nobody has used anything in a terminal.
    let mut counter = with_a_key();
    counter.question();
    assert!(counter.begins_at(&answer(json!({ "model_usage": {} }))));
    let events = counter.count(&json!({ "m": sum(10_000, 3, 0.02) }));
    assert_eq!(told(&events), [(10_000, 3, Some(20_000_000))]);
    // The answer to a stop is another one.
    let stop = json!({ "type": "control_response", "response": { "request_id": "stop" } });
    assert!(!counter.begins_at(&stop));
}

#[tokio::test]
async fn a_sum_that_may_contain_the_past_is_not_written_down() {
    let refused = json!({ "type": "control_response", "response": {
        "subtype": "error", "request_id": "before", "error": "Unsupported control request subtype: get_usage" } });
    let mut renamed = sum(50_000, 1, 0.1);
    renamed["input"] = renamed["inputTokens"].take();
    let answers = [
        None,
        Some(refused),
        Some(answer(json!({}))),
        Some(answer(json!({ "model_usage": null }))),
        Some(answer(json!({ "model_usage": { "m": null } }))),
        Some(answer(json!({ "model_usage": { "m": renamed } }))),
    ];
    let init = |version: Value| json!({ "type": "system", "subtype": "init", "claude_code_version": version, "apiKeySource": "ANTHROPIC_API_KEY" });
    let whole = [(60_000, 4, Some(120_000_000))];
    for (version, expected) in [
        (json!("2.1.277"), [UNKNOWN]),
        (json!("2.1.358"), [UNKNOWN]),
        (Value::Null, [UNKNOWN]),
        // Every process of this one begins at zero.
        (json!("2.1.276"), whole),
    ] {
        for answer in &answers {
            let mut counter = Counter::default();
            counter.question();
            if let Some(answer) = answer {
                assert!(counter.begins_at(answer));
            }
            counter.see_who_pays(&init(version.clone())).await;
            says(&mut counter, "m").await;
            let events = counter.count(&json!({ "m": sum(60_000, 4, 0.12) }));
            assert_eq!(told(&events), expected, "{version} {answer:?}");
            // From here on, it is known where the next one begins.
            says(&mut counter, "m").await;
            let events = counter.count(&json!({ "m": sum(60_100, 5, 0.13) }));
            assert_eq!(told(&events), [(100, 1, Some(10_000_000))]);
        }
    }
}

#[tokio::test]
async fn an_answer_without_numbers_is_unknown_and_not_nothing() {
    for nothing in [Value::Null, json!({}), json!({ "m": null })] {
        let mut counter = with_a_key();
        says(&mut counter, "m").await;
        counter.count(&json!({ "m": sum(100, 1, 0.1) }));
        says(&mut counter, "m").await;
        let events = counter.count(&nothing);
        let expected = Event::Used(Used {
            model: "m".to_owned(),
            paid: Some(Paid::Key),
            ..Used::default()
        });
        assert_eq!(events, [expected], "{nothing}");
        // Once is enough.
        assert_eq!(counter.give_up().await, None);
        // No model has worked, only Claude Code itself.
        says(&mut counter, "<synthetic>").await;
        assert!(counter.count(&nothing).is_empty());
        // The next totals still have all of it.
        let events = counter.count(&json!({ "m": sum(130, 2, 0.15) }));
        assert_eq!(told(&events), [(30, 1, Some(50_000_000))]);
    }
}

#[tokio::test]
async fn totals_that_go_back_begin_anew_with_what_they_cost() {
    let before = json!({ "m": sum(50_000, 10, 0.1), "n": sum(100, 1, 0.01) });
    let after = |now: Value| {
        let mut counter = with_a_key();
        counter.count(&before);
        counter.count(&now)
    };
    let n = (200, 2, Some(20_000_000));
    // Both begin anew, though one of them alone would not show it.
    let less = json!({ "m": sum(1000, 1, 0.02), "n": sum(200, 2, 0.02) });
    assert_eq!(told(&after(less)), [(1000, 1, Some(20_000_000)), n]);
    // It has already used more than before, but only what it cost shows that.
    let beyond = json!({ "m": sum(60_000, 11, 0.02), "n": sum(200, 2, 0.02) });
    assert_eq!(told(&after(beyond)), [(60_000, 11, Some(20_000_000)), n]);
    // Whoever does not know what it cost before does not know the difference.
    let mut counter = with_a_key();
    let mut nameless = sum(50_000, 10, 0.1);
    nameless["costUSD"].take();
    counter.count(&json!({ "m": nameless }));
    let events = counter.count(&json!({ "m": sum(50_100, 11, 0.2) }));
    assert_eq!(told(&events), [(100, 1, None)]);
    // One is gone, so nobody knows what the others contain.
    let mut counter = with_a_key();
    counter.count(&before);
    says(&mut counter, "m").await;
    let events = counter.count(&json!({ "m": sum(60_000, 11, 0.2) }));
    assert_eq!(told(&events), [UNKNOWN]);
}

#[tokio::test]
async fn a_turn_that_breaks_off_was_not_free() {
    let mut counter = with_a_key();
    assert_eq!(counter.give_up().await, None);
    // Claude Code reports its own errors like this.
    says(&mut counter, "<synthetic>").await;
    assert_eq!(counter.give_up().await, None);
    says(&mut counter, "claude-test").await;
    let Some(Event::Used(used)) = counter.give_up().await else {
        panic!("nothing");
    };
    assert_eq!((used.model.as_str(), used.cost), ("claude-test", None));
    assert_eq!(
        (used.paid, used.tokens),
        (Some(Paid::Key), Tokens::default())
    );
    // Once is enough, and a turn with its numbers needs none.
    assert_eq!(counter.give_up().await, None);
    says(&mut counter, "claude-test").await;
    counter.count(&json!({ "claude-test": sum(0, 1, 0.1) }));
    assert_eq!(counter.give_up().await, None);
}
