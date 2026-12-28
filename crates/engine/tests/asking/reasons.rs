//! Regressions from two real conversations with local models.

use crate::common::TestRepo;
use crate::common::asking::{ask, chat_server, fixture, results};
use owo_git_domain::chat::{Consent, Question};
use owo_git_domain::model::Language;
use owo_git_domain::task::Outcome::{Done, Failed, Refused};
use owo_git_engine::ai::Progress;
use serde_json::{Value, json};
use tokio::sync::mpsc;

const DENIED: &str = "This program does not allow this command, the user was not asked:";

fn git(args: &[&str]) -> (&'static str, Value) {
    ("propose_git", json!({ "args": args }))
}

fn read(path: &str) -> (&'static str, Value) {
    ("read_file", json!({ "path": path }))
}

#[tokio::test]
async fn the_program_never_blames_the_user_for_a_missing_file() {
    // Even when a model ignores the instructions and tries every step anyway.
    let server = chat_server(&[
        git(&["cat", "hello.txt"]),
        read("hello.txt"),
        read("hello.txt"),
        git(&["add", "hello.txt", "--summary=hello"]),
        git(&["add", "hello.txt"]),
    ])
    .await;
    let it = fixture(TestRepo::new(), "ollama", &server.url).await;
    let (progress, mut events) = mpsc::channel(32);
    let work = async {
        let answer = it
            .workspace
            .ask_about(
                &it.id,
                None,
                "Write hello.txt at the project root.",
                Language::English,
                &progress,
            )
            .await;
        drop(progress);
        answer.unwrap()
    };
    let watch = async {
        while let Some(event) = events.recv().await {
            assert!(
                !matches!(event, Progress::Asks { .. } | Progress::Changed),
                "{event:?}"
            );
        }
    };
    let (answer, ()) = tokio::join!(work, watch);
    let prompt = server.body(0)["messages"][0]["content"]
        .as_str()
        .unwrap()
        .to_owned();
    for phrase in [
        "write, create, edit or delete",
        "do not try Git",
        "file contents",
        "agent in Tasks",
    ] {
        assert!(prompt.contains(phrase), "{phrase}");
    }
    let found = results(&server);
    assert_eq!(found.len(), 5);
    for at in [0, 3] {
        assert!(found[at].starts_with(DENIED), "{}", found[at]);
    }
    for message in &found[1..3] {
        assert!(message.contains("Change the path") && message.contains("find_files"));
    }
    assert!(
        found[4].contains("pathspec") && found[4].contains("hello.txt"),
        "{}",
        found[4]
    );
    assert!(answer.used.iter().all(|tool| tool.outcome == Failed));
    let codes: Vec<_> = answer
        .reasons
        .iter()
        .map(|reason| reason.as_ref().unwrap().error.as_str())
        .collect();
    assert_eq!(
        codes,
        [
            "ai_command_denied",
            "file_missing",
            "file_missing",
            "ai_command_denied",
            "file_missing"
        ]
    );
    assert!(!it.repo.path.join("hello.txt").exists());
    assert_eq!(it.repo.git(&["status", "--porcelain"]), "");
}

#[tokio::test]
async fn only_a_possible_command_can_be_declined() {
    let server = chat_server(&[git(&["add", "hello.txt"]), read(".env")]).await;
    let repo = TestRepo::new();
    repo.write("hello.txt", "hello");
    let it = fixture(repo, "ollama", &server.url).await;
    let (answer, questions, changed) = ask(&it, Consent::No).await;
    assert!(matches!(questions.as_slice(), [Question::Git { .. }]));
    assert!(!changed);
    let answer = answer.unwrap();
    assert!(answer.used.iter().all(|tool| tool.outcome == Refused));
    assert_eq!(
        answer.reasons[0].as_ref().unwrap().error,
        "ai_user_declined"
    );
    assert_eq!(
        answer.reasons[1].as_ref().unwrap().error,
        "ai_sensitive_file"
    );
    assert!(results(&server)[0].contains("user looked at it and said no"));
    assert_eq!(it.repo.git(&["diff", "--cached", "--name-only"]), "");
}

#[tokio::test]
async fn the_first_read_and_the_live_and_saved_rows_name_the_file_git_found() {
    let path = "crates/domain/src/model.rs";
    let repo = TestRepo::new();
    repo.write(path, "pub struct Model;\n");
    let call = read("src/model.rs");
    let server = chat_server(&[
        call.clone(),
        call.clone(),
        call,
        (
            "read_file",
            json!({"path":"src/model.rs","first":1,"last":20}),
        ),
    ])
    .await;
    let it = fixture(repo, "ollama", &server.url).await;
    let (progress, mut events) = mpsc::channel(64);
    let answer = it
        .workspace
        .ask_about(
            &it.id,
            None,
            "Read src/model.rs",
            Language::English,
            &progress,
        )
        .await
        .unwrap();
    let mut ended = Vec::new();
    while let Ok(event) = events.try_recv() {
        if matches!(event, Progress::ToolEnded { .. }) {
            ended.push(serde_json::to_value(event).unwrap());
        }
    }
    assert_eq!(ended.len(), 4);
    let chat = it.workspace.chat(&it.id, &answer.chat.id).unwrap();
    assert_eq!(chat.messages[1].used, answer.used);
    for (at, text) in results(&server).iter().enumerate() {
        let about = if at == 3 {
            format!("{path} · 1–20")
        } else {
            path.to_owned()
        };
        assert!(text.contains(path) && text.contains("pub struct Model;"));
        assert_eq!(answer.used[at].outcome, Done);
        assert_eq!(answer.used[at].about, about);
        assert_eq!(ended[at]["about"], about);
        assert!(ended[at].get("error").is_none());
    }
}

#[tokio::test]
async fn ambiguous_names_are_choices_not_guesses_and_private_names_stay_private() {
    let repo = TestRepo::new();
    let paths = ["a, b/src/model.rs", "crates/domain/src/model.rs"];
    for name in paths {
        repo.write(name, "not read");
    }
    repo.write("secrets/model.key", "private");
    let server = chat_server(&[
        read("src/model.rs"),
        read("model.py"),
        ("find_files", json!({"words":"model"})),
    ])
    .await;
    let it = fixture(repo, "ollama", &server.url).await;
    let answer = ask(&it, Consent::No).await.0.unwrap();
    for text in results(&server) {
        assert!(!text.contains("not read") && !text.contains("model.key"));
        assert!(paths.iter().all(|path| text.contains(path)), "{text}");
    }
    assert_eq!(
        answer.reasons[0].as_ref().unwrap().error,
        "ai_ambiguous_path"
    );
    for reason in &answer.reasons[..2] {
        assert_eq!(reason.as_ref().unwrap().choices, paths);
    }
    let chat = it.workspace.chat(&it.id, &answer.chat.id).unwrap();
    assert_eq!(chat.messages[1].reasons, answer.reasons);
}
