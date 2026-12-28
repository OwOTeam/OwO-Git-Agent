use super::*;
use crate::store::{Home, new_entry};

#[tokio::test]
async fn expiry_refuses_everyone_and_the_hour_belongs_to_the_agent_and_project() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(workspace);
    let repo = workspace.restore(new_entry(home.path())).unwrap();
    // Join a question at the instant its time is up.
    let (sender, answer) = oneshot::channel();
    let open = Reading {
        id: "expired".into(),
        project: repo.id.clone(),
        name: repo.name,
        talk: None,
        ask: None,
        above: false,
        readers: vec![Reader {
            ends: Deadline::after(0),
            number: 0,
            access: None,
            name: None,
            answer: sender,
        }],
    };
    lock(&workspace.requests.reads).open.push(open);
    assert!(
        workspace
            .answer_read("expired", ReadDecision::Allow)
            .is_err()
    );
    let visitor = Visitor::new("one", "a", "");
    assert_eq!(
        workspace
            .ask_to_read(&repo.id, &visitor, &ToolTime::new())
            .await,
        Some(EXPIRED)
    );
    assert_eq!(answer.await.unwrap(), Some(EXPIRED));
    assert_eq!(
        workspace
            .ask_to_read(&repo.id, &visitor, &ToolTime::new())
            .await,
        Some(REFUSED)
    );
    assert!(workspace.requests(None).await.reads.is_empty());
    let mut reads = lock(&workspace.requests.reads);
    let key = (repo.id, visitor.name);
    let now = Deadline::after(0).wall;
    assert!((3598..=3600).contains(&(reads.quiet[&key].wall - now)));
    assert_eq!(reads.quiet.len(), 2);
    reads.quiet.insert(key.clone(), Deadline::after(0));
    reads.forget();
    assert!(!reads.quiet.contains_key(&key));
    assert_eq!(reads.quiet.len(), 1);
}

#[tokio::test]
async fn a_conversation_expires_without_granting_access_or_silencing_code_requests() {
    use owo_git_domain::board::Agent;
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let mut repo = new_entry(home.path());
    repo.ai_policy = AiPolicy::Allow;
    let repo = workspace.restore(repo).unwrap();
    let mut settings = workspace.settings();
    settings.read_claude = Some(true);
    settings.read_codex = Some(true);
    workspace.save_settings(settings).unwrap();
    let visitor = Visitor::new("one", "reader", "");
    let access = workspace.start_reading(
        &repo.id,
        &visitor,
        Some(Agent::Claude),
        "try",
        ToolTime::new(),
    );
    workspace.code_for_records(&access).await.unwrap();
    // Only the engine can confirm ownership. This skips just the last question.
    workspace.ask_for_records(&access, true).await.unwrap();
    assert!(workspace.requests(None).await.reads.is_empty());
    let reader = workspace.clone();
    let call = tokio::spawn(async move { reader.ask_for_records(&access, false).await });
    let id = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if let Some(one) = workspace.requests(None).await.reads.first() {
                break one.id.clone();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    {
        let mut reads = lock(&workspace.requests.reads);
        let now = Deadline::after(0);
        assert!((48..=50).contains(&(reads.open[0].ends().wall - now.wall)));
        reads.open[0].readers[0].ends = now;
    }
    assert!(workspace.answer_read(&id, ReadDecision::Once).is_err());
    workspace.requests.expire_read(&id);
    assert_eq!(call.await.unwrap().unwrap_err().code, EXPIRED);
    {
        let reads = lock(&workspace.requests.reads);
        let until = reads.sharing.quiet[&(repo.id.clone(), visitor.name.clone())];
        assert!((3598..=3600).contains(&(until.wall - Deadline::after(0).wall)));
        assert!(reads.quiet.is_empty());
    }
    let list = workspace.start_reading(&repo.id, &visitor, None, "", ToolTime::new());
    let mut settings = workspace.settings();
    settings.read_claude = Some(false);
    workspace.save_settings(settings.clone()).unwrap();
    settings.read_claude = Some(true);
    workspace.save_settings(settings).unwrap();
    assert_eq!(list.check(&workspace).unwrap_err().code, "talk_read_off");
}
