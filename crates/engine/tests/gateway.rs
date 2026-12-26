//! A gateway or server of the user's own: its address, and what it is called.
#![allow(clippy::unwrap_used)]

use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ProviderChange, Workspace};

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
