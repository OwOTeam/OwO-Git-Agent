#[path = "batch.rs"]
mod batch;

use super::{Fixture, Method, Path, fs, json, key, service};

pub(super) fn gone(waiting: &Path) {
    let child = fs::read_to_string(waiting).unwrap();
    service::wait_for("child stopped", || {
        let alive = std::process::Command::new("kill")
            .args(["-0", child.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        (!alive).then_some(())
    });
}

#[tokio::test]
async fn git_still_asks_and_quit_ends_the_process_tree() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        let path = f.begin(f.task("stage")).await;
        for allow in [false, true] {
            if allow {
                f.say(&path, "stage", "").await;
            }
            let asking = f.wait(&path, "asking").await;
            let git = asking["steps"]
                .as_array()
                .unwrap()
                .iter()
                .rev()
                .find(|step| step["kind"] == "git")
                .unwrap();
            assert!(git["rehearsal"]["after"].is_object());
            f.send(
                Method::POST,
                &format!("{path}/answer"),
                json!({"request":git["id"], "allow":allow}),
                "",
            )
            .await;
            f.wait(&path, "ready").await;
            let status = fs::read_to_string(f.home.path().join("stage-status")).unwrap();
            assert_eq!(status == "0", allow);
        }
        f.say(&path, "wait", "").await;
        let waiting = f.home.path().join("waiting");
        service::wait_for("child running", || {
            fs::read_to_string(&waiting).ok().filter(|s| !s.is_empty())
        });
        f.service.quit().await;
        gone(&waiting);
    }
}

#[tokio::test]
async fn deleted_settings_keep_the_last_and_the_open_tasks_model_visible() {
    let f = Fixture::new("codex").await;
    let path = f.begin(f.task("look")).await;
    let task = f.wait(&path, "ready").await;
    let id = task["id"].as_str().unwrap();
    f.send(Method::DELETE, "/providers/custom/keys/main", json!({}), "")
        .await;
    f.send(
        Method::PUT,
        "/providers/custom",
        json!({"base_url":"","model":""}),
        "",
    )
    .await;
    let models = format!("{}/task-models", f.base);
    let last = f.get(&models).await;
    assert_eq!(last["last"], f.route);
    let source = &last["sources"][0];
    assert_eq!(source["id"], "custom");
    assert_eq!(source["reason"], "ai_not_configured");
    assert_eq!(source["models"][0]["model"], f.route["model"]);
    assert_eq!(source["models"][0]["available"], false);

    // Simulate a later task that no longer uses this provider.
    let project = f.base.rsplit('/').next().unwrap();
    fs::remove_file(
        f.home
            .path()
            .join("task-models")
            .join(format!("{project}.json")),
    )
    .unwrap();
    assert_eq!(f.get(&models).await["sources"], json!([]));
    let retained = f.get(&format!("{models}?task={id}&provider=custom")).await;
    assert_eq!(retained["sources"], last["sources"]);
    f.service.quit().await;
}

#[tokio::test]
async fn changing_provider_starts_without_the_previous_thread() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        let path = f.begin(f.task("work")).await;
        let old = f.wait(&path, "ready").await;
        let preview = f
            .send(
                Method::POST,
                &format!("{}/task-models/preview", f.base),
                json!({"task":old["id"],"route":f.route,"permission":"manual"}),
                "",
            )
            .await;
        let (provider, model, next) = if agent == "claude" {
            ("custom", "fixture-model", "codex")
        } else {
            ("anthropic", "claude-sonnet-4-6", "claude")
        };
        let route = json!({"provider":provider,"model":model});
        f.send(
            Method::PUT,
            &format!("/providers/{provider}"),
            json!({"model":model,"base_url":f.url,"key":key()}),
            "",
        )
        .await;
        f.send(
            Method::PUT,
            &format!("{path}/model"),
            json!({"route":route,"seen_route":f.seen(&json!({"permission":"manual","route":route})).await}),
            "",
        )
        .await;
        f.send(
            Method::POST,
            &format!("{path}/say"),
            json!({"text":"stale","seen_route":preview["seen_route"]}),
            "relay_choice_changed",
        )
        .await;
        f.say(&path, "work", "").await;
        let task = f.wait(&path, "ready").await;
        assert_eq!(task["agent"], next);
        assert_eq!(task["route"], route);
        assert_ne!(task["conversation"], old["conversation"]);
        f.service.quit().await;
    }
}

#[tokio::test]
async fn metered_plan_records_an_unknown_price_and_survives_removal_from_the_list() {
    for agent in ["claude", "codex"] {
        let mut f = Fixture::new(agent).await;
        // A cloud alias on the loopback stand-in. Never send data off this machine.
        let model = format!("{}-cloud", f.route["model"].as_str().unwrap());
        f.route["model"] = json!(model);
        let mut body = f.task("only talk");
        body["permission"] = json!("plan");
        let preview = f
            .send(
                Method::POST,
                &format!("{}/task-models/preview", f.base),
                json!({"route":f.route,"permission":"plan"}),
                "",
            )
            .await;
        assert_eq!(preview["payer"], "metered");
        assert_eq!(preview["will_try"], true);
        let path = f.begin(body).await;
        let done = f.wait(&path, "ready").await;
        assert_eq!(done["payer"], "metered");
        assert_eq!(
            done["bill"],
            json!({"requests":1,"incomplete":false,"cost":null})
        );
        assert_eq!(
            f.get(&format!("{}/tasks", f.base)).await[0]["bill"],
            done["bill"]
        );
        let repo = f.send(Method::DELETE, &f.base, json!({}), "").await;
        assert_ne!(f.service.read(&f.service.token, &path).await.0, 200);
        f.send(Method::POST, "/projects/restore", repo, "").await;
        assert_eq!(f.get(&path).await["route"], f.route);
        assert_eq!(
            f.get(&format!("{}/task-models", f.base)).await["last"],
            f.route
        );
        f.service.quit().await;
    }
}

#[tokio::test]
async fn a_trial_can_be_revoked_before_either_prompt() {
    for (agent, marker) in [
        ("claude", "stall"),
        ("codex", "stall"),
        ("claude", "stall-probe"),
        ("codex", "stall-probe"),
    ] {
        let f = Fixture::new(agent).await;
        let mut body = f.route.clone();
        body["seen_route"] = f.seen(&f.task("work")).await;
        fs::write(f.home.path().join(marker), "").unwrap();
        let change = async {
            while !f.home.path().join("stalled").exists() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            if agent == "claude" {
                f.policy("local_only").await;
            } else {
                f.configure(&f.url, format!("{}-new", super::key())).await;
            }
        };
        let request = f.send(Method::POST, "/agents/tries", body, "relay_choice_changed");
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            tokio::join!(request, change)
        })
        .await
        .unwrap();
        assert_eq!(
            f.home.path().join("tried").exists(),
            marker == "stall-probe"
        );
        assert!(!f.home.path().join("second-probe").exists());
        f.service.quit().await;
    }
}

#[tokio::test]
async fn discard_can_resume_after_removing_the_branch_and_then_the_snapshot() {
    use super::review::git;
    let f = Fixture::new("codex").await;
    git(&f, &["config", "user.name", "Test"]);
    git(&f, &["config", "user.email", "test@example.invalid"]);
    git(&f, &["commit", "--allow-empty", "-m", "init"]);
    let mut body = f.task("work");
    body["tree"] = json!(true);
    let path = f.begin(body).await;
    let task = f.wait(&path, "ready").await;
    let id = task["id"].as_str().unwrap();
    let branch = task["tree"]["branch"].as_str().unwrap();
    let discard = format!("{path}/discard");
    let snapshot = format!("refs/owo-task/{id}");
    let lock = f.repo.path().join(".git").join(format!("{snapshot}.lock"));
    fs::write(&lock, "").unwrap();
    f.send(Method::POST, &discard, json!({}), "git_locked")
        .await;
    assert!(!Path::new(task["tree"]["folder"].as_str().unwrap()).exists());
    assert!(git(&f, &["branch", "--list", branch]).is_empty());
    assert!(!git(&f, &["for-each-ref", &snapshot]).is_empty());
    fs::remove_file(lock).unwrap();

    // Now the final write fails. The in-memory task must still be open.
    let record = f
        .home
        .path()
        .join("routed-tasks")
        .join(f.base.rsplit('/').next().unwrap())
        .join(format!("{id}.json"));
    let saved = f.home.path().join("saved");
    fs::rename(&record, &saved).unwrap();
    fs::create_dir(&record).unwrap();
    f.send(Method::POST, &discard, json!({}), "io_failed").await;
    assert!(git(&f, &["for-each-ref", &snapshot]).is_empty());
    fs::remove_dir(&record).unwrap();
    fs::rename(saved, record).unwrap();
    let done = f.send(Method::POST, &discard, json!({}), "").await;
    assert_eq!(done["state"], "discarded");
    f.service.quit().await;
}

#[tokio::test]
async fn changing_only_the_default_keeps_the_trial_for_retry_and_resume() {
    let f = Fixture::new("codex").await;
    let mut body = f.task("approve");
    body["check"] = json!({"command":"test -f fixed","rounds":1});
    let path = f.begin(body).await;
    let asking = f.wait(&path, "asking").await;
    let models = format!("{}/task-models", f.base);
    let before = f.get(&models).await;
    f.send(
        Method::PUT,
        "/providers/custom",
        json!({"base_url":f.url,"model":"other"}),
        "",
    )
    .await;
    let after = f.get(&models).await;
    assert_ne!(before["revision"], after["revision"]);
    let source = after["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "custom")
        .unwrap();
    assert_eq!(source["models"][0]["model"], "other");
    assert_eq!(source["models"][1]["trial"]["result"], "yes");
    let request = asking["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["kind"] == "request")
        .unwrap();
    f.send(
        Method::POST,
        &format!("{path}/answer"),
        json!({"request":request["id"],"allow":true}),
        "",
    )
    .await;
    assert_eq!(f.wait(&path, "ready").await["tries"], 1);
    f.say(&path, "work", "").await;
    assert_eq!(f.wait(&path, "ready").await["route"], f.route);
    f.check_usage(3);
    f.service.quit().await;
}
