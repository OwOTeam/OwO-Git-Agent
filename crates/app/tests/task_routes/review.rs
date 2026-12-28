use super::{Duration, Fixture, Method, Value, fs, json};
use std::process::Command;

#[tokio::test]
async fn stale_permission_trial_payer_and_missing_receipts_require_a_preview() {
    let f = Fixture::new("codex").await;
    let tasks = format!("{}/tasks", f.base);
    let stale = "relay_choice_changed";
    let mut body = f.task("look");
    f.send(Method::POST, &tasks, body.clone(), stale).await;
    body["seen_route"] = f.seen(&body).await;
    body["permission"] = json!("full");
    f.send(Method::POST, &tasks, body.clone(), stale).await;
    body["permission"] = json!("manual");
    for (marker, payer) in [("remote", "metered"), ("unknown", "unknown")] {
        let file = f.home.path().join(marker);
        fs::write(&file, "").unwrap();
        f.send(Method::POST, &tasks, body.clone(), stale).await;
        let sources = f
            .get(&format!("{}/task-models?provider=custom", f.base))
            .await;
        let source = sources["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "custom")
            .unwrap();
        assert_eq!(source["models"][0]["payer"], payer);
        fs::remove_file(file).unwrap();
    }
    // The local alias moves while the trial reads its context window.
    let flip = f.home.path().join("flip");
    fs::write(&flip, "").unwrap();
    f.send(Method::POST, &tasks, body.clone(), stale).await;
    fs::remove_file(flip).unwrap();
    fs::remove_file(f.home.path().join("remote")).unwrap();
    let path = f.begin(body.clone()).await;
    f.wait(&path, "ready").await;
    assert!(!f.repo.path().join("answer.txt").exists());
    // The preview said a trial was needed, but a different window has run it.
    f.send(Method::POST, &tasks, body, stale).await;
    f.send(
        Method::POST,
        &format!("{path}/say"),
        json!({"text":"more"}),
        stale,
    )
    .await;
    f.send(
        Method::PUT,
        &format!("{path}/model"),
        json!({"route":f.route}),
        stale,
    )
    .await;
    f.service.quit().await;
}

#[tokio::test]
async fn stop_during_resume_restores_last_turn_and_releases_the_project() {
    let f = Fixture::new("codex").await;
    let path = f.begin(f.task("only talk")).await;
    let before = f.wait(&path, "failed").await;
    let seen = f.seen(&before).await;
    let other = f.begin(f.task("look")).await;
    let second = f.wait(&other, "ready").await;
    let also = f.seen(&second).await;
    fs::write(f.home.path().join("stall"), "").unwrap();
    let saying = async {
        f.send(
            Method::POST,
            &format!("{path}/say"),
            json!({"text":"work","seen_route":seen}),
            "cancelled",
        )
        .await
    };
    let stop = async {
        let working = f.wait(&path, "working").await;
        assert_eq!(working["starting"], true);
        f.send(
            Method::POST,
            &format!("{other}/say"),
            json!({"text":"work","seen_route":also}),
            "task_running",
        )
        .await;
        f.send(Method::POST, &format!("{path}/stop"), json!({}), "")
            .await;
    };
    tokio::join!(saying, stop);
    assert_eq!(f.get(&path).await, before);
    fs::remove_file(f.home.path().join("stall")).unwrap();
    f.say(&other, "work", "").await;
    f.wait(&other, "ready").await;
    f.service.quit().await;
}

#[tokio::test]
async fn a_failed_tool_or_a_question_cannot_complete_a_task() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        let path = f.begin(f.task("fail")).await;
        assert_eq!(f.wait(&path, "failed").await["result"], "nothing_done");
        if agent == "claude" {
            f.say(&path, "question", "").await;
            assert_eq!(f.wait(&path, "failed").await["result"], "nothing_done");
        }
        let mut body = f.task("auto");
        body["permission"] = json!("auto");
        let next = f.begin(body).await;
        f.wait(&next, "ready").await;
        assert!(f.repo.path().join("answer.txt").is_file());
        f.service.quit().await;
    }
}

#[tokio::test]
async fn approval_waiting_for_a_report_cannot_revive_a_stopped_task() {
    let f = Fixture::new("claude").await;
    let path = f.begin(f.task("late")).await;
    super::service::wait_for("waiting for report", || {
        f.home.path().join("pending").exists().then_some(())
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    f.send(Method::POST, &format!("{path}/stop"), json!({}), "")
        .await;
    let stopped = f.wait(&path, "stopped").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(f.get(&path).await, stopped);
    f.service.quit().await;
}

#[tokio::test]
async fn refused_requests_are_in_the_ledger_only_and_stream_errors_stop_the_turn() {
    let f = Fixture::new("claude").await;
    let path = f.begin(f.task("retry")).await;
    let task = f.wait(&path, "ready").await;
    assert_eq!(
        task["bill"],
        json!({"requests":1,"incomplete":false,"cost":0})
    );
    f.check_usage(2);
    f.say(&path, "stream-failure", "").await;
    let stopped = f.wait(&path, "stopped").await;
    assert_eq!(
        stopped["bill"],
        json!({"requests":2,"incomplete":true,"cost":0})
    );
    assert_eq!(
        f.get(&format!("{}/tasks", f.base)).await[0]["bill"],
        stopped["bill"]
    );
    f.check_usage(3);
    f.service.quit().await;
}

pub(super) fn git(f: &Fixture, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(f.repo.path())
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[tokio::test]
async fn only_the_tasks_own_worktree_lock_is_released() {
    let f = Fixture::new("codex").await;
    git(&f, &["config", "user.name", "Test"]);
    git(&f, &["config", "user.email", "test@example.invalid"]);
    git(&f, &["commit", "--allow-empty", "-m", "init"]);
    for end in ["discard", "accept", "gone", "owner"] {
        let mut body = f.task("work");
        body["tree"] = Value::Bool(true);
        let path = f.begin(body).await;
        let task = f.wait(&path, "ready").await;
        let folder = task["tree"]["folder"].as_str().unwrap();
        let trees = || git(&f, &["worktree", "list", "--porcelain"]);
        assert!(trees().contains("locked OwO! routed task"));
        if end == "gone" {
            fs::remove_dir_all(folder).unwrap();
        }
        if end == "owner" {
            git(&f, &["worktree", "unlock", folder]);
            git(&f, &["worktree", "lock", "--reason", "owner", folder]);
            let head = git(&f, &["-C", folder, "rev-parse", "HEAD"]);
            let refusal = f
                .send(
                    Method::POST,
                    &format!("{path}/accept"),
                    json!({"message":"leave untouched"}),
                    "tree_locked",
                )
                .await;
            assert!(
                refusal["details"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("git worktree unlock")
            );
            assert!(
                refusal["details"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("owner")
            );
            assert_eq!(head, git(&f, &["-C", folder, "rev-parse", "HEAD"]));
            let (status, _) = f
                .service
                .ask(
                    &f.service.token,
                    Method::POST,
                    &format!("{path}/discard"),
                    &json!({}),
                )
                .await;
            assert!(status >= 400 && trees().contains("locked owner"));
            git(&f, &["worktree", "unlock", folder]);
        }
        if end == "accept" {
            f.send(
                Method::POST,
                &format!("{path}/accept"),
                json!({"message":"keep work"}),
                "",
            )
            .await;
        } else {
            f.send(Method::POST, &format!("{path}/discard"), json!({}), "")
                .await;
        }
        assert!(!trees().contains(folder));
    }
    f.service.quit().await;
}

#[tokio::test]
async fn claude_uses_the_host_permission_even_when_the_client_is_in_default_mode() {
    let f = Fixture::new("claude").await;
    for (permission, text) in [("plan", "plan"), ("auto", "protected"), ("full", "full")] {
        let mut body = f.task(text);
        body["permission"] = json!(permission);
        let path = f.begin(body).await;
        if permission == "auto" {
            let task = f.wait(&path, "asking").await;
            let step = task["steps"]
                .as_array()
                .unwrap()
                .iter()
                .find(|step| step["kind"] == "request")
                .unwrap();
            assert_eq!(step["about"], ".codex/config.toml");
            f.send(
                Method::POST,
                &format!("{path}/answer"),
                json!({"request":step["id"],"allow":false}),
                "",
            )
            .await;
            f.wait(&path, "failed").await;
        } else {
            f.wait(&path, "ready").await;
        }
        // The stand-in records the decision in a harmless file.
        assert_eq!(
            f.repo.path().join("answer.txt").is_file(),
            permission == "full"
        );
    }
    f.service.quit().await;
}

#[tokio::test]
async fn testing_tools_requires_the_exact_preview_before_any_provider_request() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        let mut request = f.route.clone();
        let stale = "relay_choice_changed";
        let url = "/agents/tries";
        f.send(Method::POST, url, request.clone(), stale).await;
        request["seen_route"] = f.seen(&f.task("work")).await;
        let mut changed = request.clone();
        changed["model"] = json!(format!("{}-other", f.route["model"].as_str().unwrap()));
        f.send(Method::POST, url, changed, stale).await;
        f.configure(&f.url, format!("{}-other", super::key())).await;
        f.send(Method::POST, url, request.clone(), stale).await;
        request["seen_route"] = f.seen(&f.task("work")).await;
        let trap = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        f.configure(
            &format!("http://{}", trap.local_addr().unwrap()),
            format!("{}-other", super::key()),
        )
        .await;
        tokio::select! {
            biased;
            _ = trap.accept() => panic!("a stale preview contacted the new address"),
            _ = f.send(Method::POST, url, request.clone(), stale) => {}
        }
        f.configure(&f.url, super::key()).await;
        request["seen_route"] = f.seen(&f.task("work")).await;
        assert_eq!(
            f.send(Method::POST, url, request.clone(), "").await["result"],
            "yes"
        );
        f.send(Method::POST, url, request.clone(), stale).await;
        request["seen_route"] = f.seen(&f.task("work")).await;
        assert_eq!(
            f.send(Method::POST, url, request, "").await["result"],
            "yes"
        );
        f.check_usage(0);
        f.service.quit().await;
    }
}

#[tokio::test]
async fn listing_uses_the_recorded_total_across_turns_and_price_changes() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        fs::write(f.home.path().join("remote"), "").unwrap();
        let mut price = json!({"provider":f.route["provider"],"model":f.route["model"],"price":{"input":2,"output":3,"cached":0,"cache_write":0}});
        f.send(Method::PUT, "/usage/price", price.clone(), "").await;
        let path = f.begin(f.task("work")).await;
        assert_eq!(f.wait(&path, "ready").await["bill"]["cost"], 22);
        f.say(&path, "work", "").await;
        let done = f.wait(&path, "ready").await;
        assert_eq!(done["bill"]["cost"], 44);
        price["price"]["input"] = json!(100);
        f.send(Method::PUT, "/usage/price", price, "").await;
        assert_eq!(
            f.get(&format!("{}/tasks", f.base)).await[0]["bill"],
            done["bill"]
        );
        f.service.quit().await;
    }
}

#[tokio::test]
async fn an_unexpected_claude_mode_stops_before_work() {
    let f = Fixture::new("claude").await;
    let path = f.begin(f.task("wrong-mode")).await;
    let task = f.wait(&path, "failed").await;
    assert_eq!(
        task["steps"].as_array().unwrap().last().unwrap()["code"],
        "agent_failed"
    );
    assert!(task["conversation"].is_null());
    f.check_usage(0);
    f.service.quit().await;
}

async fn failed_start(marker: &str, error: &str) -> (Fixture, String, Value) {
    let f = Fixture::new("codex").await;
    git(&f, &["config", "user.name", "Test"]);
    git(&f, &["config", "user.email", "test@example.invalid"]);
    git(&f, &["commit", "--allow-empty", "-m", "init"]);
    fs::write(f.home.path().join(marker), "").unwrap();
    let mut body = f.task("work");
    body["tree"] = json!(true);
    body["seen_route"] = f.seen(&body).await;
    let url = format!("{}/tasks", f.base);
    f.send(Method::POST, &url, body, error).await;
    let summary = &f.get(&url).await[0];
    assert_eq!(summary["state"], "failed");
    let path = format!("{url}/{}", summary["id"].as_str().unwrap());
    let task = f.get(&path).await;
    let problem = task["steps"].as_array().unwrap().last().unwrap();
    assert_eq!(problem["code"], error);
    (f, path, task)
}

#[tokio::test]
async fn rollback_failure_keeps_a_discardable_record() {
    let (f, path, task) = failed_start("prevent-cleanup", "tree_locked").await;
    let folder = task["tree"]["folder"].as_str().unwrap();
    git(&f, &["worktree", "unlock", folder]);
    f.send(Method::POST, &format!("{path}/discard"), json!({}), "")
        .await;
    f.service.quit().await;
}

#[tokio::test]
async fn failed_start_preserves_edits_and_allows_resume() {
    let marker = "edit-before-failure";
    let (f, path, task) = failed_start(marker, "file_changed").await;
    let folder = super::Path::new(task["tree"]["folder"].as_str().unwrap());
    let notes = folder.join("notes.txt");
    assert_eq!(fs::read_to_string(&notes).unwrap(), "keep this");
    fs::remove_file(f.home.path().join(marker)).unwrap();
    f.say(&path, "work", "").await;
    f.wait(&path, "ready").await;
    assert!(notes.exists());
    f.service.quit().await;
}
