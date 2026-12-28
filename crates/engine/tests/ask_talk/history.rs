use super::*;

#[tokio::test]
async fn startup_stops_unfinished_records_and_forgets_removed_projects() {
    let it = setup().await;
    it.subscribed().await;
    finish(it.ask("claude", "one")).await.unwrap();
    let file = it.history_file();
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let one = &mut data["content"]["asks"][0];
    one["state"] = json!("running");
    one["answer"] = Value::Null;
    one["ended_at"] = Value::Null;
    fs::write(&file, data.to_string()).unwrap();
    let home = Home::isolated_in(it.home.path());
    let before = fs::read(&file).unwrap();
    let _hook = Workspace::open(home.clone()).unwrap();
    assert_eq!(fs::read(&file).unwrap(), before);
    let service = Workspace::open_service(home.clone()).unwrap();
    let view = json!(service.asks(&it.id).unwrap());
    assert_eq!(view["asks"][0]["state"], "stopped");
    assert_eq!(view["left_this_hour"], 9);
    service.remove(&it.id).unwrap();
    drop(service);
    let _hook = Workspace::open(home.clone()).unwrap();
    assert!(file.exists());
    let _again = Workspace::open_service(home).unwrap();
    assert!(!file.exists());
}

#[tokio::test]
async fn the_history_keeps_only_the_last_hundred_recent_questions() {
    let it = setup().await;
    it.subscribed().await;
    finish(it.ask("claude", "first")).await.unwrap();
    let file = it.history_file();
    let mut disk: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let records = disk["content"]["asks"].as_array_mut().unwrap();
    let sample = records[0].clone();
    for index in 1..100 {
        let mut row = sample.clone();
        row["id"] = json!(format!("old-{index}"));
        records.push(row);
    }
    fs::write(&file, disk.to_string()).unwrap();
    finish(it.ask("claude", "second")).await.unwrap();
    let history = it.history();
    assert_eq!(history["asks"].as_array().unwrap().len(), 100);
    assert_eq!(history["asks"][0]["question"], "second");
    assert_eq!(history["asks"][99]["id"], "old-98");
    let mut disk: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    disk["content"]["asks"][99]["started_at"] = json!("2000-01-01T00:00:00Z");
    fs::write(&file, disk.to_string()).unwrap();
    assert_eq!(it.history()["asks"].as_array().unwrap().len(), 99);
    finish(it.ask("claude", "third")).await.unwrap();
    let disk = fs::read_to_string(&file).unwrap();
    assert!(!disk.contains("2000-01-01T00:00:00Z"));
    let mut disk: Value = serde_json::from_str(&disk).unwrap();
    let rows = disk["content"]["asks"].as_array_mut().unwrap();
    let mut extra = rows[0].clone();
    extra["id"] = json!("overflow");
    rows.push(extra);
    fs::write(&file, disk.to_string()).unwrap();
    let service = Workspace::open_service(Home::isolated_in(it.home.path())).unwrap();
    assert_eq!(service.asks(&it.id).unwrap().left_this_hour, 0);
}

#[tokio::test]
async fn neither_hooks_nor_a_second_service_can_recover_a_live_question() {
    let mut it = setup().await;
    let home = Home::isolated_in(it.home.path());
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    it.workspace = Arc::new(
        Workspace::open_service(home.clone())
            .unwrap()
            .with_agents(&dir.join("claude"), &dir.join("codex"))
            .with_speaker(&it.home.path().join("missing")),
    );
    it.subscribed().await;
    let call = it.ask("claude", "wait-copy");
    ready(&it.repo.path).await;
    let before = fs::read(it.history_file()).unwrap();
    let _hook = Workspace::open(home.clone()).unwrap();
    let error = Workspace::open_service(home).err().unwrap();
    assert_eq!(error.code, "already_running");
    assert_eq!(before, fs::read(it.history_file()).unwrap());
    assert_eq!(it.history()["asks"][0]["state"], "running");
    it.workspace.end_sharing("bridge");
    refused(call, "cancelled").await;
    gone(&it.repo.path).await;
    assert_eq!(it.history()["asks"][0]["state"], "stopped");
}

#[tokio::test]
async fn another_project_cannot_probe_the_busy_slot_before_or_after_approval() {
    let it = setup().await;
    it.subscribed().await;
    let sibling = it.repo.path.parent().unwrap().join("sibling");
    it.repo
        .git(&["clone", "-q", ".", sibling.to_str().unwrap()]);
    let mut other = it.workspace.add(&sibling).await.unwrap();
    other.ai_policy = AiPolicy::Allow;
    it.workspace.update(other).unwrap();
    let first = it.ask("claude", "wait-copy");
    ready(&it.repo.path).await;
    let args = json!({"agent":"claude","id":"one","question":"probe"});
    let second = it.call(&sibling, "ask_talk", args);
    let view = it.pending().await;
    it.workspace
        .answer_read(&view.id, ReadDecision::Once)
        .unwrap();
    refused(second, "unknown_talk").await;
    it.workspace.end_sharing("bridge");
    refused(first, "cancelled").await;
    gone(&it.repo.path).await;
}

#[tokio::test]
async fn bad_history_is_kept_and_only_that_project_loses_one_hour() {
    let mut large = br#"{"schema_version":1,"content":{"asks":[],"starts":[]}}"#.to_vec();
    large.resize(4 * 1024 * 1024 + 1, b' ');
    let too_many = json!({"schema_version":1,"content":{"asks":[],"starts":vec![0;11]}});
    for bytes in [b"broken".to_vec(), large, too_many.to_string().into_bytes()] {
        let it = setup().await;
        let other = it
            .workspace
            .restore(owo_git_engine::store::new_entry(&it.file("other")))
            .unwrap();
        let file = it.history_file();
        let dir = file.parent().unwrap();
        fs::create_dir_all(dir).unwrap();
        fs::write(&file, &bytes).unwrap();
        let home = Home::isolated_in(it.home.path());
        let service = Workspace::open_service(home.clone()).unwrap();
        let backup = fs::read_dir(dir)
            .unwrap()
            .map(|one| one.unwrap().path())
            .find(|path| {
                path.extension()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("damaged-")
            })
            .unwrap();
        assert_eq!(
            fs::metadata(&backup).unwrap().permissions().mode() & 0o077,
            0
        );
        assert!(fs::read(backup).unwrap() == bytes);
        assert_eq!(service.asks(&it.id).unwrap().left_this_hour, 0);
        assert_eq!(service.asks(&other.id).unwrap().left_this_hour, 10);
        let before = fs::read(&file).unwrap();
        service.clear_asks(&it.id).unwrap();
        drop(service);
        let _restart = Workspace::open_service(home).unwrap();
        assert_eq!(fs::read(&file).unwrap(), before);
        it.subscribed().await;
        refused(it.ask("claude", "again"), "ask_too_many").await;
        assert!(!it.file("ask-input").exists());
        let mut disk: Value = serde_json::from_slice(&before).unwrap();
        disk["content"]["starts"] = json!(vec![0; 10]);
        fs::write(&file, disk.to_string()).unwrap();
        assert_eq!(it.history()["left_this_hour"], 10);
    }
}
