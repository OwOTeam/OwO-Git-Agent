#[path = "preflight.rs"]
mod preflight;
use super::*;
use owo_git_engine::workspace::{PlanChange, Program, SharingLevel::*};

#[tokio::test]
async fn first_shows_one_question_and_once_belongs_to_that_question_alone() {
    let it = setup().await;
    it.workspace.plans(true).await.unwrap();
    let first = it.ask("claude", "first");
    let view = it.pending().await;
    assert_eq!(view.level, Some(First));
    assert_eq!(view.lasting, Some(true));
    assert_eq!(view.above, Some(false));
    let ask = json!(view.ask);
    assert_eq!(ask["question"], "first");
    assert_eq!(ask["payer"], "subscription");
    assert_eq!(ask["talk_tokens"], 10);
    let next = it.ask("claude", "next");
    let another = timeout(WAIT, async {
        loop {
            let open = it.workspace.requests(None).await;
            if open.reads.len() == 2 {
                break open.reads[1].clone();
            }
            sleep(PAUSE).await;
        }
    })
    .await
    .unwrap();
    assert!(!it.repo.path.join("ask-args").exists());
    it.workspace
        .answer_read(&view.id, ReadDecision::Once)
        .unwrap();
    finish(first).await.unwrap();
    assert!(!next.is_finished());
    assert!(it.workspace.sharing().projects.is_empty());
    assert!(
        it.workspace
            .answer_read(&view.id, ReadDecision::Project)
            .is_err()
    );
    it.workspace
        .answer_read(&another.id, ReadDecision::Project)
        .unwrap();
    finish(next).await.unwrap();
    assert_eq!(it.workspace.sharing().projects[&it.id], Ask);
    finish(it.ask("codex", "without another prompt"))
        .await
        .unwrap();
}

#[tokio::test]
async fn project_overrides_global_and_each_never_offers_a_lasting_grant() {
    let mut it = setup().await;
    it.workspace.set_sharing(None, Some(Ask)).unwrap();
    it.set(Each);
    it.workspace = open(it.home.path());
    let ws = &it.workspace;
    assert_eq!(ws.sharing().all, Ask);
    assert_eq!(ws.sharing().projects[&it.id], Each);
    let old: Value =
        serde_json::from_slice(&fs::read(it.home.path().join("settings.sharing.json")).unwrap())
            .unwrap();
    assert_eq!(old["content"]["all"], false);
    assert_eq!(old["content"]["projects"], json!([]));
    let read = || it.call(&it.repo.path, "talk", json!({"agent":"claude","id":"one"}));
    for _ in 0..2 {
        let call = read();
        let view = it.pending().await;
        assert_eq!(view.level, Some(Each));
        assert_eq!(view.lasting, Some(false));
        assert!(ws.answer_read(&view.id, ReadDecision::Project).is_err());
        ws.answer_read(&view.id, ReadDecision::Once).unwrap();
        finish(call).await.unwrap();
    }
    let grant = ws.set_sharing(Some(&it.id), None).unwrap();
    assert!(grant.projects.is_empty());
    finish(read()).await.unwrap();
}

#[tokio::test]
async fn old_readers_must_grant_questions_separately_and_corruption_never_grants() {
    let mut it = setup().await;
    let home = it.home.path();
    let old = home.join("settings.sharing.json");
    let new = home.join("settings.asking.json");
    assert!(!new.exists());
    fs::write(
        &old,
        json!({"schema_version":1,"content":{"all":false,"projects":[it.id]}}).to_string(),
    )
    .unwrap();
    it.workspace = open(home);
    assert_eq!(it.workspace.sharing().projects[&it.id], Read);
    it.workspace.plans(true).await.unwrap();
    let read = it.call(&it.repo.path, "talk", json!({"agent":"claude","id":"one"}));
    finish(read).await.unwrap();
    let ask = it.ask("claude", "First question");
    let view = it.pending().await;
    assert_eq!((view.level, view.lasting), (Some(Read), Some(true)));
    it.workspace
        .answer_read(&view.id, ReadDecision::Project)
        .unwrap();
    finish(ask).await.unwrap();
    assert_eq!(open(home).sharing().projects[&it.id], Ask);
    // One file lost its grant before the other was replaced.
    fs::write(
        &old,
        json!({"schema_version":1,"content":{"all":false,"projects":[]}}).to_string(),
    )
    .unwrap();
    assert_eq!(open(home).sharing().projects[&it.id], First);
    fs::write(&new, "{").unwrap();
    let failed = Workspace::open(Home::isolated_in(home)).err().unwrap();
    assert_eq!(failed.code, "bad_file");
    assert_eq!(fs::read_to_string(new).unwrap(), "{");
}

#[tokio::test]
async fn unknown_and_metered_calls_always_ask_and_denials_cost_nothing() {
    for mode in ["unknown", "gateway", "key", "credits"] {
        let it = setup().await;
        let home = it.home.path();
        let ws = &it.workspace;
        it.set(Ask);
        let mut agent = "codex";
        if mode == "credits" {
            fs::write(home.join("credits-codex"), "100").unwrap();
            ws.change_plan(
                Program::Codex,
                &PlanChange {
                    stop_at_reserve: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        }
        if mode == "gateway" {
            it.repo
                .write(".codex/config.toml", "model_provider = 'elsewhere'");
        }
        if mode == "key" {
            agent = "claude";
            it.repo
                .write(".claude/settings.json", r#"{"apiKeyHelper":"other"}"#);
        }
        if mode != "unknown" {
            ws.plans(true).await.unwrap();
        }
        let call = it.ask(agent, "Do not run");
        let view = it.pending().await;
        let expected = if mode == "unknown" {
            "unknown"
        } else {
            "metered"
        };
        assert_eq!(json!(view.ask)["payer"], expected);
        assert_eq!(view.lasting, Some(false));
        assert!(ws.answer_read(&view.id, ReadDecision::Project).is_err());
        ws.answer_read(&view.id, ReadDecision::No).unwrap();
        refused(call, "ask_denied").await;
        assert!(!it.repo.path.join("ask-args").exists());
        assert_eq!(it.history(), json!({"asks":[],"left_this_hour":10}));
    }
}

#[tokio::test]
async fn quota_before_and_after_consent_is_the_one_of_the_target() {
    for before in [true, false] {
        let it = setup().await;
        let used = it.home.path().join("credits-codex");
        if before {
            fs::write(&used, "95").unwrap();
        }
        it.workspace.plans(true).await.unwrap();
        let call = it.ask("codex", "test");
        if !before {
            let view = it.pending().await;
            fs::write(&used, "95").unwrap();
            it.workspace.plans(true).await.unwrap();
            it.workspace
                .answer_read(&view.id, ReadDecision::Once)
                .unwrap();
        }
        let error = refused(call, "ask_quota_kept").await;
        assert!(error.detail.contains("Codex"));
        assert!(!it.repo.path.join("ask-args").exists());
        assert_eq!(it.history()["left_this_hour"], 10);
    }
}

#[tokio::test]
async fn invalid_input_revocation_and_unwritable_records_never_launch() {
    let it = setup().await;
    for text in ["", "  ", &"文".repeat(4001)] {
        refused(it.ask("claude", text), "bad_request").await;
    }
    refused(it.ask("antigravity", "why"), "bad_request").await;
    let call = it.ask("claude", "old");
    let view = it.pending().await;
    it.set(First);
    refused(call, "ask_denied").await;
    assert!(
        it.workspace
            .answer_read(&view.id, ReadDecision::Once)
            .is_err()
    );
    it.subscribed().await;
    fs::write(it.home.path().join("asks"), "not a folder").unwrap();
    assert!(finish(it.ask("claude", "why")).await.is_err());
    assert!(!it.repo.path.join("ask-args").exists());
}

#[tokio::test]
async fn a_forced_hook_or_changed_account_stops_before_turn_start() {
    for (flag, code) in [
        ("ask-forced-hook", "ask_failed"),
        ("ask-forced-server", "ask_failed"),
        ("ask-key", "ask_denied"),
        ("ask-gateway", "ask_denied"),
        ("ask-chatgpt-gateway", "ask_denied"),
    ] {
        let it = setup().await;
        it.subscribed().await;
        it.repo.write(flag, "");
        refused(it.ask("codex", "hidden"), code).await;
        assert!(!it.file("ask-input").exists());
        assert_eq!(it.history()["left_this_hour"], 10);
        assert!(it.history()["asks"][0]["answer"].is_null());
    }
}

#[tokio::test]
async fn global_grant_with_an_exception_lists_only_safe_projects_for_older_versions() {
    let it = setup().await;
    let ws = &it.workspace;
    let other = ws
        .restore(owo_git_engine::store::new_entry(&it.file("other")))
        .unwrap();
    ws.set_sharing(None, Some(Ask)).unwrap();
    it.set(Each);
    let home = it.home.path();
    let file = home.join("settings.sharing.json");
    let mut legacy: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(
        legacy["content"],
        json!({"all":false,"projects":[other.id]})
    );
    let live = open(home).sharing();
    assert_eq!(live.all, Ask);
    assert!(!live.projects.contains_key(&other.id));
    legacy["content"]["projects"] = json!([]);
    fs::write(file, legacy.to_string()).unwrap();
    let cautious = open(home).sharing();
    assert_eq!(cautious.projects[&other.id], First);
    assert_eq!(cautious.projects[&it.id], Each);
}

#[tokio::test]
async fn api_key_login_wins_over_quota_windows_and_is_charged_once() {
    for name in ["claude", "codex"] {
        let mut it = setup().await;
        let home = it.home.path();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
        let programs = ["claude", "codex"].map(|tool| {
            let path = home.join(format!("{tool}-key"));
            std::os::unix::fs::symlink(dir.join(tool), &path).unwrap();
            path
        });
        let ws = Workspace::open(Home::isolated_in(home)).unwrap();
        it.workspace = Arc::new(
            ws.with_agents(&programs[0], &programs[1])
                .with_speaker(&home.join("missing")),
        );
        it.subscribed().await;
        let call = it.ask(name, "Once");
        let view = it.pending().await;
        assert_eq!(json!(view.ask)["payer"], "metered");
        assert_eq!(view.lasting, Some(false));
        it.workspace
            .answer_read(&view.id, ReadDecision::Once)
            .unwrap();
        finish(call).await.unwrap();
        let one = &it.history()["asks"][0];
        assert_eq!(one["payer"], "metered");
        if name == "claude" {
            assert_eq!(one["cost"], 12_500_000);
        }
        let usage = it.workspace.usage(3, &Zone::fixed(0), true).unwrap();
        assert_eq!(usage.total.requests, 1);
        let another = it.ask(name, "Once more");
        let view = it.pending().await;
        it.workspace
            .answer_read(&view.id, ReadDecision::No)
            .unwrap();
        refused(another, "ask_denied").await;
        assert_eq!(it.history()["left_this_hour"], 9);
    }
}

#[tokio::test]
async fn a_missing_subfolder_cannot_resume_in_the_project_root() {
    let it = setup().await;
    it.subscribed().await;
    let folder = it.file("missing");
    let mut events = turn(30, "Gone");
    events[0]["cwd"] = json!(folder);
    it.write(&place_of(&folder).join("lost.jsonl"), &events);
    let call = it.call(
        &it.repo.path,
        "ask_talk",
        json!({"agent":"claude","id":"lost","question":"Where?"}),
    );
    let view = it.pending().await;
    it.workspace
        .answer_read(&view.id, ReadDecision::Once)
        .unwrap();
    refused(call, "ask_folder").await;
    assert!(!it.file("ask-args").exists());
}

#[tokio::test]
async fn local_only_disabled_and_paused_come_before_any_question() {
    let it = setup().await;
    it.subscribed().await;
    let ws = &it.workspace;
    let mut repo = ws.repo(&it.id).unwrap();
    repo.ai_policy = AiPolicy::LocalOnly;
    ws.update(repo).unwrap();
    refused(it.ask("claude", "secret"), "ai_local_only").await;
    ws.change_visits(owo_git_engine::workspace::VisitsChange {
        paused: Some(true),
        ..Default::default()
    })
    .unwrap();
    refused(it.ask("codex", "secret"), "agents_paused").await;
    ws.change_visits(owo_git_engine::workspace::VisitsChange {
        paused: Some(false),
        ..Default::default()
    })
    .unwrap();
    let mut repo = ws.repo(&it.id).unwrap();
    repo.ai_policy = AiPolicy::Ask;
    ws.update(repo).unwrap();
    let mut settings = ws.settings();
    settings.read_claude = Some(false);
    ws.save_settings(settings).unwrap();
    refused(it.ask("claude", "secret"), "talk_read_off").await;
    assert!(ws.requests(None).await.reads.is_empty());
    assert!(!it.file("ask-args").exists());
    assert_eq!(it.history()["left_this_hour"], 10);
}
