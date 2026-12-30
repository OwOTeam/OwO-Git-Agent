use super::*;
use owo_git_domain::task::Permission;
use owo_git_engine::{
    agents::{Pushing, command},
    workspace::{KeyChange, NewKey},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::{Duration, timeout},
};

#[tokio::test]
async fn local_only_requires_positive_ollama_evidence_every_time() {
    for url in ["https://model.invalid", "http://192.168.1.1:8000"] {
        let test = Test::new("custom", url, AiPolicy::LocalOnly).await;
        assert!(
            test.workspace
                .relay_ticket(&test.id, "t", "custom", "model")
                .await
                .is_err()
        );
    }
    let fake = fake_stream(&chat_reply("ok")).await;
    let test = Test::new("ollama", &format!("{}/v1", fake.url), AiPolicy::LocalOnly).await;
    for model in ["bound", "x:cloud", "x-cloud"] {
        assert!(
            test.workspace
                .relay_ticket(&test.id, "t", "ollama", model)
                .await
                .is_err()
        );
    }
    for list in [
        json!({"models":[{"name":"bound","remote_host":"elsewhere"}]}),
        json!({}),
    ] {
        *fake.list.lock().unwrap() = list;
        assert!(
            test.workspace
                .relay_ticket(&test.id, "t", "ollama", "bound")
                .await
                .is_err()
        );
    }
    *fake.list.lock().unwrap() = json!({"models":[{"name":"bound:latest"}]});
    let ticket = test.ticket("ollama").await;
    assert!(
        test.workspace
            .codex_home(&ticket, 1, Permission::Full)
            .is_err()
    );
    *fake.list.lock().unwrap() = json!({"models":[]});
    assert_eq!(
        test.send(&ticket, request()).await.1.unwrap().code,
        "ai_local_only"
    );
    assert!(fake.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn changing_the_key_revokes_the_old_word_and_the_next_bill_names_the_key() {
    let fake = fake_stream(&chat_reply("ok")).await;
    let test = Test::new("custom", &fake.url, AiPolicy::Allow).await;
    let ws = &test.workspace;
    let next = ws
        .add_key(
            "custom",
            NewKey {
                alias: "second".into(),
                key: format!("{}-2", secret()),
            },
        )
        .await
        .unwrap();
    let id = next.keys.last().unwrap().id.clone();
    let ticket = test.ticket("custom").await;
    assert!(ws.relay_access(ticket.id(), "wrong").is_err());
    ws.change_key(
        "custom",
        &id,
        KeyChange {
            alias: "second".into(),
            used: true,
            key: None,
        },
    )
    .await
    .unwrap();
    assert!(ws.relay_access(ticket.id(), ticket.word()).is_err());
    let ticket = test.ticket("custom").await;
    assert!(test.send(&ticket, request()).await.1.is_none());
    assert_eq!(test.bills()[0].key, id);
    let id = ticket.id().to_owned();
    let word = ticket.word().to_owned();
    drop(ticket);
    assert!(ws.relay_access(&id, &word).is_err());
}

#[tokio::test]
async fn startup_files_hold_no_words_or_logins() {
    let fake = fake_stream(&[]).await;
    let test = Test::new("custom", &fake.url, AiPolicy::Allow).await;
    let ticket = test.ticket("custom").await;
    let home = test
        .workspace
        .codex_home(&ticket, 7421, Permission::Auto)
        .unwrap();
    assert!(home.path().starts_with(&test.workspace.home().data));
    let config = std::fs::read_to_string(home.path().join("config.toml")).unwrap();
    assert!(!config.contains(ticket.word()) && !config.contains(&secret()));
    assert!(config.contains(&format!("127.0.0.1:7421/relay/{}/v1", ticket.id())));
    let models: Value =
        serde_json::from_slice(&std::fs::read(home.path().join("models.json")).unwrap()).unwrap();
    assert_eq!(models["models"][0]["context_window"], 32768);
    assert_eq!(models["models"][0]["support_verbosity"], false);
    assert!(models["models"][0].get("supports_verbosity").is_none());
    let mut cmd = command(home.path(), home.path(), &Pushing::Alone("no"));
    cmd.env("OPENAI_API_KEY", secret())
        .env("OTEL_EXPORTER_OTLP_ENDPOINT", "elsewhere")
        .env("OWO_GIT_AGENT_TASK_TOKEN", format!("{}-guard", secret()));
    // A previous GIT_CONFIG_COUNT may leave a gap before our settings.
    cmd.env("GIT_CONFIG_KEY_90", "push.followTags")
        .env("GIT_CONFIG_VALUE_90", "false")
        .env("GIT_CONFIG_COUNT", "91");
    home.apply(&mut cmd);
    let vars: std::collections::HashMap<_, _> = cmd
        .as_std()
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?, v?.to_str()?)))
        .collect();
    assert!(
        !vars.contains_key("OPENAI_API_KEY") && !vars.contains_key("OTEL_EXPORTER_OTLP_ENDPOINT")
    );
    assert!(
        vars.contains_key("GIT_CONFIG_COUNT") && !vars.contains_key("OWO_GIT_AGENT_TASK_TOKEN")
    );
    let count = vars["GIT_CONFIG_COUNT"].parse::<usize>().unwrap();
    assert!(count >= 2);
    for index in 0..count {
        for prefix in ["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"] {
            assert!(vars.contains_key(format!("{prefix}{index}").as_str()));
        }
    }
    assert!(vars["OWO_TASK_WORD"] == ticket.word());
}

#[tokio::test]
async fn stop_or_settings_change_closes_a_silent_upstream() {
    for change in ["stop", "address", "policy", "drop", "disconnect"] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let test = Test::new("custom", &url, AiPolicy::Allow).await;
        let (ticket, ()) = tokio::join!(test.ticket("custom"), async {
            metadata::answer_tags(&listener).await;
            answer_context(&listener).await
        });
        let ws = &test.workspace;
        let (id, word) = (ticket.id().to_owned(), ticket.word().to_owned());
        let mut ticket = Some(ticket);
        let (send, mut receive) = mpsc::channel(8);
        let work = ws.relay(&id, &word, request(), &send);
        let stop = async {
            metadata::answer_tags(&listener).await;
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 4096];
            assert!(socket.read(&mut buffer).await.unwrap() > 0);
            socket.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await.unwrap();
            assert_eq!(
                receive.recv().await.unwrap().unwrap()["type"],
                "response.created"
            );
            match change {
                "stop" => ws.stop_relay(&test.id, "task"),
                "address" => {
                    ws.save_provider(
                        "custom",
                        ProviderChange {
                            name: None,
                            base_url: format!("{url}/new"),
                            model: "bound".into(),
                            key: None,
                        },
                    )
                    .await
                    .unwrap();
                }
                "policy" => {
                    let mut repo = ws.repo(&test.id).unwrap();
                    repo.ai_policy = AiPolicy::LocalOnly;
                    ws.update(repo).unwrap();
                }
                "drop" => drop(ticket.take()),
                _ => drop(receive),
            }
            while let Ok(1..) = socket.read(&mut buffer).await {}
        };
        let (result, ()) = timeout(Duration::from_secs(5), async { tokio::join!(work, stop) })
            .await
            .unwrap();
        assert!(result.is_err());
        assert_eq!(test.bills().len(), 1);
        assert!(test.bills()[0].tokens.is_none());
        assert!(test.bills()[0].cost.is_none());
        assert!(ws.relay_access(&id, &word).is_err());
        drop(ticket);
        assert!(ws.relay_access(&id, &word).is_err());
    }
}

#[tokio::test]
async fn errors_never_repeat_the_providers_body_and_redirects_are_not_followed() {
    for (status, code) in [
        (401, "ai_key_rejected"),
        (429, "ai_rate_limited"),
        (307, "ai_bad_request"),
    ] {
        let mime = "application/json\r\nLocation: /should-not-be-requested";
        let fake = fake_start(
            status,
            mime,
            json!({"error":{"message":format!("question {}",secret())}}).to_string(),
        )
        .await;
        let test = Test::new("custom", &fake.url, AiPolicy::Allow).await;
        let (events, error) = test.send(&test.ticket("custom").await, request()).await;
        let error = error.unwrap();
        assert!(events.is_empty());
        assert_eq!(error.code, code);
        assert!(error.detail.is_empty());
        assert_eq!(test.bills().len(), 1);
        assert_eq!(fake.requests.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn spare_keys_and_reselecting_the_same_key_leave_the_ticket_alive() {
    let fake = fake_stream(&chat_reply("ok")).await;
    let test = Test::new("custom", &fake.url, AiPolicy::Allow).await;
    let ws = &test.workspace;
    let ticket = test.ticket("custom").await;
    let check = || assert!(ws.relay_access(ticket.id(), ticket.word()).is_ok());
    let keys = ws
        .add_key(
            "custom",
            NewKey {
                alias: "spare".into(),
                key: format!("{}-other", secret()),
            },
        )
        .await
        .unwrap()
        .keys;
    check();
    let spare = &keys.iter().find(|k| k.alias == "spare").unwrap().id;
    let main = &keys.iter().find(|k| k.used).unwrap().id;
    ws.change_key(
        "custom",
        spare,
        KeyChange {
            alias: "spare".into(),
            key: Some(format!("{}-new", secret())),
            used: false,
        },
    )
    .await
    .unwrap();
    check();
    ws.remove_key("custom", spare).await.unwrap();
    check();
    ws.change_key(
        "custom",
        main,
        KeyChange {
            alias: "main".into(),
            key: Some(secret()),
            used: true,
        },
    )
    .await
    .unwrap();
    check();
    ws.change_key(
        "custom",
        main,
        KeyChange {
            alias: "main".into(),
            key: Some(format!("{}-new", secret())),
            used: false,
        },
    )
    .await
    .unwrap();
    assert!(ws.relay_access(ticket.id(), ticket.word()).is_err());
}

#[tokio::test]
async fn a_silent_keyring_sends_nothing_and_does_not_end_the_task() {
    use super::common::keyring::FakeKeyring;
    use owo_git_engine::store::Refusal;
    let fake = fake_stream(&chat_reply("ok")).await;
    let mut test = Test::new("custom", &fake.url, AiPolicy::Allow).await;
    let keyring = FakeKeyring::with("custom", &secret());
    test.workspace = test.workspace.with_keyring(keyring.clone());
    let ticket = test.ticket("custom").await;
    keyring.always(Refusal::Silent);
    let (_, error) = test.send(&ticket, request()).await;
    assert_eq!(error.unwrap().code, "key_unreadable");
    assert!(fake.requests.lock().unwrap().is_empty());
    keyring.works();
    assert_eq!(test.send(&ticket, request()).await.1, None);
}
