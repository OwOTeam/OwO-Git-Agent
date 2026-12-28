use super::*;
use owo_git_engine::workspace::SharingLevel::{Ask, Each, First};

#[tokio::test]
async fn a_work_tree_and_its_subfolders_cannot_be_shared_by_a_nested_project() {
    let it = setup().await;
    it.subscribed().await;
    let ws = &it.workspace;
    ws.set_sharing(None, Some(Ask)).unwrap();
    let tree = it.repo.path.with_file_name("tree");
    it.repo
        .git(&["worktree", "add", "-q", "--detach", tree.to_str().unwrap()]);
    let deeper = tree.join("group");
    fs::create_dir(&deeper).unwrap();
    for (folder, talk, at) in [(&tree, "checkout", 60), (&deeper, "deeper", 65)] {
        in_folder(&it, folder, talk, at);
        let path = folder.join("nested");
        it.repo.git(&["clone", "-q", ".", path.to_str().unwrap()]);
        let mut repo = ws.add(&path).await.unwrap();
        repo.ai_policy = AiPolicy::Allow;
        let child = ws.update(repo).unwrap();
        let board = ws.scan_board(&child.id, Some(true), None).await.unwrap();
        assert!(board.above.is_none());
        let args = json!({"agent":"claude","id":talk,"question":"why"});
        let list = finish(it.call(&path, "talks", json!({}))).await.unwrap();
        assert!(!list.contains(talk));
        refused(it.call(&path, "talk", args.clone()), "unknown_talk").await;
        let ask = it.call(&path, "ask_talk", args.clone());
        let view = it.pending().await;
        assert_eq!(view.above, Some(false));
        ws.answer_read(&view.id, ReadDecision::Once).unwrap();
        refused(ask, "unknown_talk").await;
        assert!(!folder.join("ask-args").exists());
        // A caller in the outer project still belongs to it.
        let list = finish(it.call(folder, "talks", json!({"project":child.id})))
            .await
            .unwrap();
        assert!(list.contains(talk) && list.contains("Title"));
        finish(it.call(folder, "talk", args)).await.unwrap();
    }
}

#[tokio::test]
async fn ownership_is_checked_again_after_a_new_work_tree_appears() {
    let it = setup().await;
    let ws = &it.workspace;
    let tree = it.repo.path.with_file_name("tree");
    let child = tree.join("nested");
    fs::create_dir(&tree).unwrap();
    it.repo.git(&["clone", "-q", ".", child.to_str().unwrap()]);
    let mut repo = ws.add(&child).await.unwrap();
    repo.ai_policy = AiPolicy::Allow;
    let repo = ws.update(repo).unwrap();
    in_folder(&it, &tree, "shared", 45);
    ws.scan_board(&repo.id, Some(true), None).await.unwrap();
    let list = || it.call(&child, "talks", json!({}));
    assert!(finish(list()).await.unwrap().contains("shared"));

    let parked = tree.with_file_name("parked");
    fs::rename(&tree, &parked).unwrap();
    it.repo
        .git(&["worktree", "add", "-q", "--detach", tree.to_str().unwrap()]);
    fs::rename(parked.join("nested"), &child).unwrap();
    assert!(!finish(list()).await.unwrap().contains("shared"));
    assert!(
        ws.scan_board(&repo.id, None, None)
            .await
            .unwrap()
            .above
            .is_none()
    );
}

#[tokio::test]
async fn a_failed_removal_keeps_the_stricter_project_setting() {
    let it = setup().await;
    let ws = &it.workspace;
    ws.set_sharing(None, Some(Ask)).unwrap();
    it.set(Each);
    let home = it.home.path();
    let file = home.join("projects.json");
    let backup = home.join("saved");
    fs::rename(&file, &backup).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(ws.remove(&it.id).is_err());
    assert_eq!(ws.sharing().projects[&it.id], Each);
    fs::remove_dir(&file).unwrap();
    fs::rename(backup, file).unwrap();
    assert_eq!(open(home).sharing().projects[&it.id], Each);
    ws.remove(&it.id).unwrap();
    assert!(ws.sharing().projects.is_empty());
}

#[tokio::test]
async fn an_interrupted_downgrade_also_applies_to_future_projects() {
    let it = setup().await;
    let ws = &it.workspace;
    ws.set_sharing(None, Some(Ask)).unwrap();
    it.set(Each);
    let home = it.home.path();
    let file = home.join("settings.sharing.json");
    let backup = home.join("saved");
    fs::rename(&file, &backup).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(ws.set_sharing(None, Some(First)).is_err());
    assert_eq!(ws.sharing().all, Each);
    fs::remove_dir(&file).unwrap();
    fs::rename(backup, file).unwrap();
    let restored = open(home);
    assert_eq!(restored.sharing().all, First);
    assert_eq!(restored.sharing().projects[&it.id], Each);
    let path = it.repo.path.with_file_name("added");
    it.repo.git(&["clone", "-q", ".", path.to_str().unwrap()]);
    let repo = restored.add(&path).await.unwrap();
    let view = restored.sharing();
    assert_eq!(
        view.projects.get(&repo.id).copied().unwrap_or(view.all),
        First
    );
}

#[tokio::test]
async fn an_unknown_client_cannot_put_its_title_on_the_lock_screen() {
    let it = setup().await;
    let home = it.home.path();
    let script = home.join("speaker");
    let file = home.join("speaker.out");
    fs::write(&script, "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.out\"\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let none = Path::new("/no/agent");
    let ws = Workspace::open(Home::isolated_in(home)).unwrap();
    let ws = Arc::new(ws.with_agents(none, none).with_speaker(&script));
    let secret = format!("ghp_{}", "q7Rt2mZx9KpL".repeat(3));
    let caller = Caller::Outside(Visitor::new("one", "unknown", &secret));
    let args = json!({"folder":it.repo.path,"agent":"claude","id":"one","question":"private"});
    let call = tokio::spawn(async move { ws.use_tool(&caller, "ask_talk", &args).await });
    let message = timeout(WAIT, async {
        loop {
            let text = fs::read_to_string(&file).unwrap_or_default();
            if text.lines().count() >= 2 {
                break text;
            }
            sleep(PAUSE).await;
        }
    })
    .await
    .unwrap();
    assert!(!message.contains(&secret));
    assert!(!message.contains("private") && !message.contains("Title"));
    assert!(
        ["An agent", "一个智能体", "Ein Agent"]
            .iter()
            .any(|label| message.starts_with(label))
    );
    call.abort();
    let _ = call.await;
}
