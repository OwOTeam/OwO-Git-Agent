use super::{
    AgentPolicy, AiPolicy, FakeServer, Home, ProviderChange, Workspace, new_entry, secret,
};
use owo_git_engine::workspace::NewKey;

#[tokio::test]
async fn task_sources_follow_setup_not_the_catalog_or_empty_key_records() {
    let folder = tempfile::tempdir().unwrap();
    let absent = folder.path().join("absent");
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_agents(&absent, &absent);
    let id = workspace
        .restore(new_entry(&folder.path().join("local")))
        .unwrap()
        .id;
    let list = async || {
        workspace
            .task_models(&id, None, None)
            .await
            .unwrap()
            .sources
    };
    assert!(list().await.is_empty());
    let key = NewKey {
        alias: String::new(),
        key: secret(),
    };
    let view = workspace.add_key("openai", key).await.unwrap();
    assert!(view.set_up);
    let sources = list().await;
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].id, "openai");
    assert_eq!(sources[0].reason, Some("agent_not_found"));
    let removed = workspace.remove_key("openai", "main").await.unwrap();
    assert!(!removed.set_up);
    assert!(list().await.is_empty());

    let mut settings = workspace.settings();
    settings.default_provider = Some("lmstudio".into());
    workspace.save_settings(settings).unwrap();
    let sources = list().await;
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].id, "lmstudio");
}

#[tokio::test]
async fn an_address_without_a_model_is_listed_without_contacting_it() {
    let server = FakeServer::start(200, "application/json", r#"{"data":[]}"#.into()).await;
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("stand-in");
    std::fs::write(&program, "").unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_agents(&program, &program);
    let mut repo = new_entry(&folder.path().join("local"));
    repo.ai_policy = AiPolicy::Allow;
    repo.agent_policy = AgentPolicy::Allow;
    let id = workspace.restore(repo).unwrap().id;
    let change = ProviderChange {
        base_url: server.url.clone(),
        model: String::new(),
        name: None,
        key: None,
    };
    let view = workspace.save_provider("custom", change).await.unwrap();
    assert!(view.set_up && !view.ready);
    let list = workspace.task_models(&id, None, None).await.unwrap();
    assert_eq!(list.sources.len(), 1);
    assert_eq!(list.sources[0].id, "custom");
    assert!(list.sources[0].available);
    assert!(server.requests.lock().unwrap().is_empty());
    workspace
        .task_models(&id, Some("custom"), None)
        .await
        .unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}
