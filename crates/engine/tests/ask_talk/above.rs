use super::*;
#[path = "ownership.rs"]
mod ownership;

fn in_folder(it: &Fixture, folder: &Path, id: &str, at: i64) {
    let mut events = turn(at, &format!("Words in {id}"));
    events[0]["cwd"] = json!(folder);
    it.write(&place_of(folder).join(format!("{id}.jsonl")), &events);
}

#[tokio::test]
async fn only_the_exact_explicit_parent_is_shared_and_the_caller_must_choose() {
    let it = setup().await;
    it.subscribed().await;
    let ws = &it.workspace;
    ws.set_sharing(None, Some(SharingLevel::Ask)).unwrap();
    let above = it.repo.path.parent().unwrap();
    in_folder(&it, above, "above", 42);
    in_folder(&it, &above.join("notes"), "notes", 46);
    let sibling = async |name: &str| {
        let path = above.join(name);
        it.repo.git(&["clone", "-q", ".", path.to_str().unwrap()]);
        let mut repo = ws.add(&path).await.unwrap();
        repo.ai_policy = AiPolicy::Allow;
        ws.update(repo).unwrap()
    };
    let other = sibling("other").await;
    let hidden = sibling("unrelated").await;
    let board = ws.scan_board(&hidden.id, None, None).await.unwrap();
    assert!(board.above.unwrap().used);
    let list = |folder: &Path| it.call(folder, "talks", json!({}));
    refused(list(above), "unknown_project").await;
    let view = finish(list(Path::new(&hidden.path))).await.unwrap();
    assert!(!view.contains("above"));
    ws.scan_board(&it.id, Some(true), None).await.unwrap();
    for dir in [above, &it.repo.path] {
        let view = finish(list(dir)).await.unwrap();
        assert!(view.contains("above") && view.contains("Title") && !view.contains("notes"));
        let id = if dir == above { "one" } else { "above" };
        let arg = json!({"agent":"claude","id":id,"question":"why"});
        finish(it.call(dir, "talk", arg.clone())).await.unwrap();
        finish(it.call(dir, "ask_talk", arg)).await.unwrap();
    }
    assert!(above.join("ask-input").is_file() && it.file("ask-input").is_file());
    refused(
        it.call(above, "project_status", json!({})),
        "unknown_project",
    )
    .await;
    ws.scan_board(&other.id, Some(true), None).await.unwrap();
    for args in [json!({}), json!({"project":hidden.id})] {
        let error = refused(it.call(above, "talks", args), "which_project").await;
        assert!(error.detail.contains("repo") && error.detail.contains("other"));
        assert!(!error.detail.contains("unrelated"));
    }
    for choice in [&it.id, "repo"] {
        let result = finish(it.call(above, "talks", json!({"project":choice})))
            .await
            .unwrap();
        assert!(result.contains("Title"));
    }
    let selected = finish(it.call(above, "talks", json!({"project":other.name})))
        .await
        .unwrap();
    assert!(selected.contains("above") && !selected.contains("Title"));
}

#[tokio::test]
async fn unchecking_the_parent_withdraws_pending_requests_and_stops_a_copy() {
    let it = setup().await;
    let above = it.repo.path.parent().unwrap();
    let ws = &it.workspace;
    in_folder(&it, above, "above", 60);
    let scan = async |choice| {
        ws.scan_board(&it.id, Some(choice), None).await.unwrap();
    };
    scan(true).await;
    let pending = it.ask_from_parent(above);
    let view = it.pending().await;
    assert_eq!(view.above, Some(true));
    scan(false).await;
    refused(pending, "ask_denied").await;
    assert!(!it.file("ask-args").exists());
    scan(true).await;
    it.subscribed().await;
    let call = it.call(
        &it.repo.path,
        "ask_talk",
        json!({"agent":"claude","id":"above","question":"wait-copy"}),
    );
    ready(above).await;
    scan(false).await;
    refused(call, "ask_denied").await;
    gone(above).await;
    refused(
        it.call(
            &it.repo.path,
            "talk",
            json!({"agent":"claude","id":"above"}),
        ),
        "unknown_talk",
    )
    .await;
}

impl Fixture {
    fn ask_from_parent(&self, folder: &Path) -> Call {
        self.call(
            folder,
            "ask_talk",
            json!({"agent":"claude","id":"one","question":"why"}),
        )
    }
}
