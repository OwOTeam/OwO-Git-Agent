//! A gateway or server of the user's own: its address, and what it is called.
#![allow(clippy::unwrap_used)]

use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewKey, ProviderChange, Workspace};

#[tokio::test]
async fn a_gateway_of_the_user_can_have_a_name() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let save = async |id: &str, name: Option<&str>| {
        let change = ProviderChange {
            name: name.map(str::to_owned),
            base_url: "http://127.0.0.1:9/v1".to_owned(),
            model: "large".to_owned(),
            key: None,
        };
        workspace.save_provider(id, change).await
    };
    let usual = save("custom", None).await.unwrap();
    assert!(!usual.named && usual.name.starts_with("Custom gateway"));
    let named = save("custom", Some("  Our   gateway ")).await.unwrap();
    assert_eq!((named.name.as_str(), named.named), ("Our gateway", true));
    // Whoever does not say a name keeps it, and an empty one takes it away.
    assert_eq!(save("custom", None).await.unwrap().name, "Our gateway");
    assert_eq!(save("custom", Some("")).await.unwrap().name, usual.name);
    // The others keep the name everybody knows them by.
    for (id, name) in [("deepseek", "Mine"), ("custom", &"x".repeat(41))] {
        assert_eq!(save(id, Some(name)).await.unwrap_err().code, "bad_request");
    }
}

/// What versions before the name have written stays readable, and is written
/// back without one.
#[tokio::test]
async fn a_gateway_that_was_set_up_before_names_is_still_there() {
    let home = tempfile::tempdir().unwrap();
    let place = Home::isolated_in(home.path());
    let file = place.config.join("providers.json");
    std::fs::create_dir_all(&place.config).unwrap();
    let before = r#"{ "schema_version": 1, "content": { "providers": {
        "custom": { "base_url": "http://127.0.0.1:9/v1", "model": "large" } } } }"#;
    std::fs::write(&file, before).unwrap();
    let workspace = Workspace::open(place).unwrap();
    let all = workspace.providers().await;
    let custom = all.iter().find(|view| view.spec.id == "custom").unwrap();
    assert!(custom.ready && !custom.named);
    assert_eq!(custom.current_model, "large");
}

#[tokio::test]
async fn a_missing_key_cannot_replace_the_default_even_via_settings() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let mut settings = workspace.settings();
    settings.default_provider = Some("ollama".into());
    workspace.save_settings(settings.clone()).unwrap();
    // Do not change process-wide variables in a test.
    let spec = workspace
        .providers()
        .await
        .into_iter()
        .find(|view| view.spec.needs_key && !view.spec.plan && view.key_place.is_none())
        .unwrap()
        .spec;
    let change = ProviderChange {
        name: None,
        base_url: String::new(),
        model: "changed".into(),
        key: Some("  ".into()),
    };
    let failed = workspace.save_provider(spec.id, change.clone()).await;
    assert_eq!(failed.unwrap_err().code, "ai_key_missing");
    assert!(!workspace.home().config.join("providers.json").exists());
    settings.default_provider = Some(spec.id.into());
    assert_eq!(
        workspace.save_settings(settings.clone()).unwrap_err().code,
        "ai_key_missing"
    );
    let again = Workspace::open(workspace.home().clone()).unwrap();
    assert_eq!(again.settings().default_provider.as_deref(), Some("ollama"));

    let with_key = ProviderChange {
        key: Some("test-only".into()),
        ..change.clone()
    };
    workspace.save_provider(spec.id, with_key).await.unwrap();
    assert!(
        workspace
            .save_provider(spec.id, change)
            .await
            .unwrap()
            .ready
    );
    workspace.save_settings(settings.clone()).unwrap();
    // A named key still works after the original one has gone.
    let other = NewKey {
        alias: "Other".into(),
        key: "test-only-other".into(),
    };
    workspace.add_key(spec.id, other).await.unwrap();
    let remaining = workspace.remove_key(spec.id, "main").await.unwrap();
    let mut local = settings.clone();
    local.default_provider = Some("ollama".into());
    workspace.save_settings(local).unwrap();
    workspace.save_settings(settings.clone()).unwrap();
    // Losing the key later must not prevent changes to unrelated preferences.
    workspace
        .remove_key(spec.id, &remaining.keys[0].id)
        .await
        .unwrap();
    settings.online_pictures = !settings.online_pictures;
    workspace.save_settings(settings).unwrap();
}
