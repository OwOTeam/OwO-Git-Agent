use super::*;

#[tokio::test]
async fn unsafe_or_unrecognized_settings_stop_before_sending_the_question() {
    for (name, flag, code) in [
        ("claude", "ask-old", "ask_version"),
        ("claude", "ask-no-account", "ask_denied"),
        ("claude", "ask-forced-server", "ask_failed"),
        ("claude", "ask-permissions", "ask_failed"),
        ("codex", "ask-version", "ask_version"),
        ("codex", "ask-server-tools", "ask_failed"),
        ("codex", "ask-otel", "ask_failed"),
        ("codex", "ask-switched", "ask_denied"),
    ] {
        let it = setup().await;
        it.subscribed().await;
        it.repo.write(flag, "");
        refused(it.ask(name, "private"), code).await;
        assert!(!it.file("ask-input").exists());
        assert!(!it.file("ask-forked").exists());
        assert_eq!(it.history()["left_this_hour"], 10);
    }
}

#[tokio::test]
async fn the_copy_rechecks_billing_before_a_project_grant_can_release_other_waiters() {
    for name in ["claude", "codex"] {
        for (marker, code) in [
            ("ask-key", "ask_denied"),
            ("ask-fresh-quota", "ask_quota_kept"),
        ] {
            let it = setup().await;
            let ws = &it.workspace;
            ws.plans(true).await.unwrap();
            let call = it.ask(name, "first");
            let first = it.pending().await;
            assert_eq!(first.lasting, Some(true));
            let other = it.call(&it.repo.path, "talk", json!({"agent":"claude","id":"two"}));
            timeout(WAIT, async {
                while ws.requests(None).await.reads.len() != 2 {
                    sleep(PAUSE).await;
                }
            })
            .await
            .unwrap();
            it.repo.write(marker, "");
            ws.answer_read(&first.id, ReadDecision::Project).unwrap();
            refused(call, code).await;
            assert!(ws.sharing().projects.is_empty());
            assert!(open(it.home.path()).sharing().projects.is_empty());
            assert!(!it.file("ask-input").exists());
            assert!(!other.is_finished());
            assert_eq!(it.history()["left_this_hour"], 10);
            it.set(Each);
            assert!(finish(other).await.is_err());
            if marker == "ask-fresh-quota" {
                refused(it.ask(name, "next"), "ask_quota_kept").await;
            }
        }
    }
}

#[tokio::test]
async fn a_later_rate_limit_notice_also_reaches_the_workspace() {
    let it = setup().await;
    it.subscribed().await;
    finish(it.ask("codex", "later-quota")).await.unwrap();
    refused(it.ask("codex", "blocked"), "ask_quota_kept").await;
}

#[tokio::test]
async fn a_namespace_is_a_tool_too() {
    let it = setup().await;
    it.subscribed().await;
    refused(it.ask("codex", "message-user"), "ask_used_tool").await;
    assert_eq!(it.history()["asks"][0]["answer"], Value::Null);
}

#[tokio::test]
async fn a_refused_start_returns_its_slot_and_creates_no_usage() {
    let it = setup().await;
    it.subscribed().await;
    refused(it.ask("codex", "reject-turn"), "ask_failed").await;
    assert_eq!(it.history()["left_this_hour"], 10);
    let used = it.workspace.usage(3, &Zone::fixed(0), true).unwrap().total;
    assert_eq!(used.requests, 0);
}

#[tokio::test]
async fn a_cancelled_start_keeps_only_the_usage_seen_after_the_fork() {
    for text in ["no-reply", "early-usage no-reply", "early-usage"] {
        let it = setup().await;
        it.subscribed().await;
        it.repo.write("ask-live-baseline", "");
        let call = it.ask("codex", &format!("wait-copy {text}"));
        ready(&it.repo.path).await;
        if text.contains("early-usage") {
            // The notice after the usage has reached the workspace.
            timeout(WAIT, async {
                loop {
                    let plans = it.workspace.saved_plans().await;
                    if plans.iter().any(|plan| {
                        plan.agent == Program::Codex
                            && plan.windows.iter().any(|window| window.left == 29)
                    }) {
                        break;
                    }
                    sleep(PAUSE).await;
                }
            })
            .await
            .unwrap();
        }
        let id = it.history()["asks"][0]["id"].as_str().unwrap().to_owned();
        it.workspace.stop_ask(&id).unwrap();
        refused(call, "ask_stopped").await;
        gone(&it.repo.path).await;
        let used = it.workspace.usage(3, &Zone::fixed(0), true).unwrap().total;
        assert_eq!(it.history()["left_this_hour"], 9);
        let tokens = &it.history()["asks"][0]["tokens"];
        if text.contains("early-usage") {
            assert_eq!(used.requests, 1);
            assert_eq!(used.input + used.output, 12);
            assert_eq!(tokens["output"], 2);
        } else {
            assert_eq!(used.requests, 0);
            assert!(tokens.is_null());
        }
    }
}

#[tokio::test]
async fn a_changed_route_requires_a_new_one_time_decision_even_on_ask() {
    let it = setup().await;
    it.subscribed().await;
    it.repo.write("ask-key", "");
    refused(it.ask("codex", "first"), "ask_denied").await;
    assert!(!it.file("ask-input").exists());
    let next = it.ask("codex", "second");
    let view = it.pending().await;
    assert_eq!(view.lasting, Some(false));
    assert_ne!(json!(view.ask)["payer"], "subscription");
    it.workspace
        .answer_read(&view.id, ReadDecision::Once)
        .unwrap();
    finish(next).await.unwrap();
    assert_eq!(it.history()["asks"][0]["payer"], "metered");
    assert_eq!(it.history()["left_this_hour"], 9);
}
