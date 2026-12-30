//! A key that is not there, and one that cannot be read right now. The keyring
//! is a stand-in: no test may reach the one of the user.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::keyring::FakeKeyring;
use owo_git_engine::store::{Home, KeyPlace, Refusal, SecretStore};
use owo_git_engine::workspace::{
    Before, KeyChange, Mark, NewKey, NewServer, ProviderChange, ProviderView, Reach, ServerChange,
    Workspace,
};
use std::sync::Arc;
use tempfile::TempDir;

fn store(keyring: &Arc<FakeKeyring>) -> (TempDir, SecretStore) {
    let folder = tempfile::tempdir().unwrap();
    let store = SecretStore::new(&Home::isolated_in(folder.path()));
    (folder, store.with_keyring(keyring.clone()))
}

fn file(folder: &TempDir) -> String {
    std::fs::read_to_string(folder.path().join("keys.json")).unwrap_or_default()
}

#[tokio::test]
async fn there_and_not_there_and_unread_are_three_answers() {
    let keyring = FakeKeyring::with("one", "made-up");
    let (_folder, store) = store(&keyring);
    let found = Some(("made-up".to_owned(), KeyPlace::Keyring));
    assert_eq!(store.get("one").await.unwrap(), found);
    assert_eq!(store.get("two").await.unwrap(), None);
    for refusal in [Refusal::Silent, Refusal::Refused] {
        keyring.always(refusal);
        for id in ["one", "two"] {
            assert_eq!(store.get(id).await.unwrap_err().code, "key_unreadable");
        }
    }
    keyring.works();
    assert_eq!(store.get("one").await.unwrap(), found);
}

#[tokio::test]
async fn a_short_silence_is_waited_for_and_a_long_one_only_once() {
    let keyring = FakeKeyring::with("one", "made-up");
    let (_folder, store) = store(&keyring);
    keyring.for_a_while(Refusal::Silent, 0, 2);
    assert!(store.get("one").await.unwrap().is_some());
    assert_eq!(keyring.asked(), 3);

    keyring.always(Refusal::Silent);
    assert!(store.get("one").await.is_err());
    assert_eq!(keyring.asked(), 3);
    // The next ones on the same page.
    assert!(store.get("two").await.is_err());
    assert_eq!(keyring.asked(), 1);

    // Asking again would open the question for the password a second time.
    keyring.always(Refusal::Refused);
    assert!(store.get("one").await.is_err());
    assert_eq!(keyring.asked(), 1);
}

#[tokio::test]
async fn an_older_copy_in_the_file_does_not_take_the_place_of_an_unread_key() {
    let keyring = FakeKeyring::new();
    let (_folder, store) = store(&keyring);
    keyring.always(Refusal::NoKeyring);
    assert_eq!(store.set("one", "older").await.unwrap(), KeyPlace::File);
    let older = Some(("older".to_owned(), KeyPlace::File));
    assert_eq!(store.get("one").await.unwrap(), older);
    // Version 1.0.0 could leave both behind.
    keyring.works();
    keyring.put("one", "newer");
    keyring.always(Refusal::Silent);
    assert_eq!(store.get("one").await.unwrap_err().code, "key_unreadable");
    keyring.works();
    let newer = Some(("newer".to_owned(), KeyPlace::Keyring));
    assert_eq!(store.get("one").await.unwrap(), newer);
}

#[tokio::test]
async fn nothing_changes_while_the_keyring_is_silent() {
    let keyring = FakeKeyring::with("one", "made-up");
    let (folder, store) = store(&keyring);
    for refusal in [Refusal::Silent, Refusal::Refused] {
        keyring.always(refusal);
        for id in ["one", "two"] {
            let failed = store.set(id, "other").await.unwrap_err();
            assert_eq!(failed.code, "keyring_failed");
            assert!(!failed.to_string().contains("other"));
            assert_eq!(store.remove(id).await.unwrap_err().code, "keyring_failed");
        }
    }
    keyring.works();
    assert_eq!(keyring.entry("one").as_deref(), Some("made-up"));
    assert!(!file(&folder).contains("other"));
    store.remove("one").await.unwrap();
    // Twice is no mistake.
    store.remove("one").await.unwrap();
    assert_eq!(store.get("one").await.unwrap(), None);
}

#[tokio::test]
async fn the_file_takes_what_the_keyring_has_no_room_for() {
    let keyring = FakeKeyring::with("one", "short");
    let (folder, store) = store(&keyring);
    // Only the first call, which is the one that writes.
    keyring.for_a_while(Refusal::Refused, 0, 1);
    assert_eq!(store.set("one", "very long").await.unwrap(), KeyPlace::File);
    assert_eq!(keyring.entry("one"), None, "it would be found first");
    let long = Some(("very long".to_owned(), KeyPlace::File));
    assert_eq!(store.get("one").await.unwrap(), long);
    // And back again, without a copy in the file.
    let short = store.set("one", "short").await.unwrap();
    assert_eq!(short, KeyPlace::Keyring);
    assert!(!file(&folder).contains("very long"));
}

#[tokio::test]
async fn a_damaged_file_is_unread_and_its_words_stay_in_it() {
    let folder = tempfile::tempdir().unwrap();
    let damaged = r#"{ "schema_version": 1, "content": { "keys": "made-up" } }"#;
    std::fs::write(folder.path().join("keys.json"), damaged).unwrap();
    let store = SecretStore::new(&Home::isolated_in(folder.path()));
    let unread = store.get("one").await.unwrap_err();
    assert_eq!(unread.code, "key_unreadable");
    let failed = store.set("one", "other").await.unwrap_err();
    for error in [unread, failed] {
        assert!(!error.to_string().contains("made-up"), "{error}");
    }
    assert_eq!(file(&folder), damaged);
}

// --- Whoever uses the keys -------------------------------------------------

const PROVIDER: &str = "deepseek";

fn workspace(keyring: &Arc<FakeKeyring>) -> (TempDir, Workspace) {
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    (folder, workspace.with_keyring(keyring.clone()))
}

fn change(address: &str, key: Option<&str>) -> ProviderChange {
    ProviderChange {
        name: None,
        base_url: address.to_owned(),
        model: String::new(),
        key: key.map(str::to_owned),
    }
}

fn new_key(alias: &str, key: &str) -> NewKey {
    NewKey {
        alias: alias.to_owned(),
        key: key.to_owned(),
    }
}

async fn view(workspace: &Workspace) -> ProviderView {
    let all = workspace.providers().await;
    all.into_iter().find(|it| it.spec.id == PROVIDER).unwrap()
}

#[tokio::test]
async fn a_provider_says_that_its_key_is_unread_and_keeps_it() {
    let keyring = FakeKeyring::new();
    let (_folder, workspace) = workspace(&keyring);
    let missing = view(&workspace).await;
    assert!(!missing.key_unread && !missing.set_up && missing.key_place.is_none());
    let first = change("", Some("first"));
    workspace.save_provider(PROVIDER, first).await.unwrap();
    assert!(view(&workspace).await.ready);

    keyring.always(Refusal::Silent);
    let unread = view(&workspace).await;
    assert!(unread.key_unread && unread.set_up && !unread.ready);
    let shown = serde_json::to_string(&unread).unwrap();
    assert!(!shown.contains("first"));
    // Nothing is sent without the key, and nothing is made in its place.
    let asked = workspace.provider_models(PROVIDER).await.unwrap_err();
    assert_eq!(asked.code, "key_unreadable");
    for key in [Some("second"), None] {
        let saved = workspace.save_provider(PROVIDER, change("", key)).await;
        assert_eq!(saved.unwrap_err().code, "key_unreadable");
    }
    let removed = workspace.remove_key(PROVIDER, "main").await;
    assert_eq!(removed.unwrap_err().code, "key_unreadable");
    let replaced = KeyChange {
        alias: String::new(),
        key: Some("second".to_owned()),
        used: true,
    };
    let replaced = workspace.change_key(PROVIDER, "main", replaced).await;
    assert_eq!(replaced.unwrap_err().code, "key_unreadable");
    let added = workspace.add_key(PROVIDER, new_key("", "second")).await;
    assert_eq!(added.unwrap_err().code, "keyring_failed");
    let mut settings = workspace.settings();
    settings.default_provider = Some(PROVIDER.to_owned());
    let chosen = workspace.save_settings(settings).unwrap_err();
    assert_eq!(chosen.code, "key_unreadable");

    keyring.works();
    assert_eq!(keyring.entry(PROVIDER).as_deref(), Some("first"));
    let again = view(&workspace).await;
    assert!(again.ready && !again.key_unread && again.keys.len() == 1);
}

#[tokio::test]
async fn another_key_is_not_used_in_place_of_an_unread_one() {
    let keyring = FakeKeyring::new();
    let (_folder, workspace) = workspace(&keyring);
    for (alias, key) in [("mine", "first"), ("of the company", "second")] {
        let added = workspace.add_key(PROVIDER, new_key(alias, key)).await;
        added.unwrap();
    }
    keyring.only_about(PROVIDER, Refusal::Refused);
    let unread = view(&workspace).await;
    assert!(unread.key_unread && !unread.ready);
    assert!(unread.keys.len() == 1 && !unread.keys[0].used);
    let asked = workspace.provider_models(PROVIDER).await.unwrap_err();
    assert_eq!(asked.code, "key_unreadable");

    // The one that is not in use does not matter.
    let other = unread.keys[0].id.clone();
    keyring.only_about(&format!("{PROVIDER}/{other}"), Refusal::Refused);
    let ready = view(&workspace).await;
    assert!(ready.ready && !ready.key_unread);
}

/// On a computer whose keyring never answers, what has worked without it goes on.
#[tokio::test]
async fn a_silent_keyring_does_not_stop_what_never_had_a_key() {
    let keyring = FakeKeyring::new();
    let (_folder, workspace) = workspace(&keyring);
    let local = |key: Option<&str>| ProviderChange {
        model: "small".to_owned(),
        ..change("http://127.0.0.1:9/v1", key)
    };
    workspace
        .save_provider("ollama", local(None))
        .await
        .unwrap();
    keyring.always(Refusal::Silent);
    let all = workspace.providers().await;
    let of = |id: &str| all.iter().find(|it| it.spec.id == id).unwrap();
    assert!(of("ollama").ready && !of("ollama").key_unread);
    // Nobody has ever saved a key for this one.
    assert!(!of(PROVIDER).key_unread && !of(PROVIDER).set_up);

    // It is still not written over what may be there.
    let saved = workspace.save_provider("ollama", local(Some("new"))).await;
    assert_eq!(saved.unwrap_err().code, "key_unreadable");
    keyring.works();
    assert_eq!(keyring.entry("ollama"), None);
}

#[tokio::test]
async fn the_old_key_comes_back_if_the_new_one_cannot_be_checked() {
    let keyring = FakeKeyring::new();
    let (_folder, workspace) = workspace(&keyring);
    let old = change("http://127.0.0.1:9/old", Some("old"));
    workspace.save_provider(PROVIDER, old).await.unwrap();
    // Read, written, and then silent for as long as somebody waits.
    keyring.for_a_while(Refusal::Silent, 2, 3);
    let new = change("http://127.0.0.1:9/new", Some("new"));
    let failed = workspace.save_provider(PROVIDER, new).await.unwrap_err();
    assert_eq!(failed.code, "key_unreadable");
    keyring.works();
    assert_eq!(keyring.entry(PROVIDER).as_deref(), Some("old"));
    let now = view(&workspace).await;
    assert_eq!(now.current_url, "http://127.0.0.1:9/old");
}

#[tokio::test]
async fn what_is_not_a_secret_stays_known_after_a_silence() {
    let repo = TestRepo::new();
    let keyring = FakeKeyring::new();
    let (_folder, workspace) = workspace(&keyring);
    let id = workspace.add(&repo.path).await.unwrap().id;
    repo.write("a.ini", "password = hunter2\n");
    repo.git(&["add", "--all"]);
    let look = async || workspace.look_for_secrets(&id, &Before::Commit).await;
    let found = look().await.unwrap().findings.remove(0);
    let mark = Mark {
        id: found.id,
        path: found.path,
        kind: found.kind,
        at: String::new(),
    };
    workspace.mark_not_secret(&id, vec![mark]).await.unwrap();
    let key = keyring.entry("secret-marks").unwrap();

    keyring.for_a_while(Refusal::Silent, 0, 3);
    assert_eq!(look().await.unwrap_err().code, "key_unreadable");
    // The keyring is back, and so are the marks.
    assert_eq!(look().await.unwrap().findings, []);
    assert_eq!(keyring.entry("secret-marks"), Some(key));
}

#[cfg(unix)]
#[tokio::test]
async fn an_unread_token_is_no_reason_to_use_another_account() {
    use std::os::unix::fs::PermissionsExt;
    let keyring = FakeKeyring::with("github", "entered-here");
    let (folder, workspace) = workspace(&keyring);
    let gh = folder.path().join("gh");
    std::fs::write(&gh, "#!/bin/sh\necho of-gh\n").unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let workspace = workspace.with_github("http://127.0.0.1:9", gh.to_str());
    keyring.always(Refusal::Silent);
    let failed = [
        workspace.github_state().await.err(),
        workspace.github_client().await.err(),
        workspace.standings().await.err(),
    ];
    for error in failed {
        assert_eq!(error.unwrap().code, "key_unreadable");
    }
    let forgotten = workspace.forget_github_token().await.unwrap_err();
    assert_eq!(forgotten.code, "keyring_failed");
    keyring.works();
    assert_eq!(keyring.entry("github").as_deref(), Some("entered-here"));
    assert!(workspace.github_client().await.is_ok());
}

#[tokio::test]
async fn a_server_is_not_started_without_its_unread_key() {
    let keyring = FakeKeyring::new();
    let (_folder, workspace) = workspace(&keyring);
    let server = |name: &str| NewServer {
        name: name.to_owned(),
        reach: Reach::Program {
            line: "/no/such/program".to_owned(),
        },
        on: true,
        allowed: Vec::new(),
        secret: Some("SECRET_WORD=please".to_owned()),
    };
    let added = workspace.add_tool_server(server("first")).await.unwrap();
    assert!(added.has_secret && !added.secret_unread);
    let id = added.server.id;

    keyring.always(Refusal::Silent);
    let shown = workspace.tool_servers().await.remove(0);
    assert!(shown.secret_unread && !shown.has_secret);
    let started = workspace.test_tool_server(&id).await.unwrap_err();
    assert_eq!(started.code, "key_unreadable");
    let second = workspace.add_tool_server(server("second")).await;
    assert_eq!(second.unwrap_err().code, "key_unreadable");
    let removed = workspace.remove_tool_server(&id).await.unwrap_err();
    assert_eq!(removed.code, "keyring_failed");
    // What has nothing to do with the key goes on.
    let renamed = ServerChange {
        name: Some("renamed".to_owned()),
        ..ServerChange::default()
    };
    workspace.change_tool_server(&id, renamed).await.unwrap();

    keyring.works();
    let servers = workspace.tool_servers().await;
    assert_eq!(servers.len(), 1);
    assert!(servers[0].has_secret && servers[0].server.name == "renamed");
}
