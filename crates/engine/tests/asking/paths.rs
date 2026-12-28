//! What a local model sees after it supplies a path.
use crate::common::TestRepo;
use crate::common::asking::{ask, chat_calls, chat_server, fixture, results};
use crate::common::server::{FakeServer, chat_reply, stream_of};
use owo_git_domain::chat::Consent;
use serde_json::{Value, json};

async fn answers(repo: TestRepo, calls: &[(&str, Value)]) -> Vec<String> {
    let server = chat_server(calls).await;
    let fixture = fixture(repo, "ollama", &server.url).await;
    let (answer, _, _) = ask(&fixture, Consent::No).await;
    assert_eq!(answer.unwrap().used.len(), calls.len());
    results(&server)
}

fn read(path: &str) -> (&'static str, Value) {
    ("read_file", json!({ "path": path }))
}

#[tokio::test]
async fn recognises_the_project_file_in_each_spelling() {
    let repo = TestRepo::new();
    repo.write("README.md", "introduction");
    repo.write("src/bin/main.rs", "entry");
    repo.write("src/bin/domain.rs", "different");
    repo.write("more/README.md", "other");
    let absolute = repo.path.join("README.md");
    let calls = [
        read("./README.md"),
        read("/README.md"),
        read(absolute.to_str().unwrap()),
        read("readme.md"),
        read("  README.md  "),
        read(" 'README.md' "),
        read("\"README.md\""),
        read("`./README.md`"),
        ("read_file", json!({"file": "README.md"})),
        ("read_file", json!({"file_path": "README.md"})),
        ("read_file", json!({"filepath": "README.md"})),
        ("read_file", json!({"filename": "README.md"})),
        ("read_file", json!({"path": "README.md", "file": "main.rs"})),
        read(r"src\bin\main.rs"),
        read("main.rs"),
        read("BIN/Main.RS"),
    ];
    let found = answers(repo, &calls).await;
    for (at, result) in found.iter().enumerate() {
        let expected = if at < 13 { "introduction" } else { "entry" };
        let actual = if at < 13 {
            "README.md"
        } else {
            "src/bin/main.rs"
        };
        assert_eq!(
            result,
            &format!("{actual}\nLines 1 to 1 of 1:\n1\t{expected}\n"),
            "{:?}",
            calls[at]
        );
    }
}

#[tokio::test]
async fn scopes_search_and_history_to_the_resolved_name() {
    let repo = TestRepo::new();
    repo.write("src/main.rs", "message\n");
    repo.commit("add entry");
    repo.write("docs/other.txt", "message\n");
    repo.commit("unrelated");
    let calls = [
        (
            "search_code",
            json!({"words":"message", "file_path":r".\SRC\main.rs"}),
        ),
        ("search_code", json!({"words":"message", "path":"/Src/"})),
        ("commits", json!({"path":"`./SRC/`"})),
        ("line_history", json!({"filename":"main.rs"})),
        ("show_commit", json!({"path":"main.RS","commit":"HEAD~1"})),
    ];
    let found = answers(repo, &calls).await;
    for result in &found[..2] {
        assert_eq!(result, "1 lines:\nsrc/main.rs:1:message");
    }
    assert!(found[2].starts_with("1 commits:") && found[2].contains("add entry"));
    assert!(found[3].contains("add entry") && found[3].contains("1\tmessage"));
    assert!(found[4].contains("+message"));
}

#[tokio::test]
async fn gives_a_short_choice_or_an_actionable_reason() {
    let repo = TestRepo::new();
    for at in 0..7 {
        repo.write(&format!("src/{at}/main.rs"), "private contents");
    }
    repo.write("src/.env", "private contents");
    repo.write("big", &"x".repeat(4_000_001));
    repo.write("image", "binary\0data");
    let calls = [
        read("main.rs"),
        read("SRC/"),
        read("nothing-like-it"),
        read("src/main.py"),
        read("image"),
        read("big"),
        ("read_file", json!({"path":"file.txt", "first": 5})),
        (
            "read_file",
            json!({"path":"file.txt", "first": 3, "last": 2}),
        ),
    ];
    let found = answers(repo, &calls).await;
    assert!(found[0].contains("Ambiguous"));
    assert!(found[1].contains("folder"));
    for result in &found[..2] {
        assert_eq!(result.matches("/main.rs").count(), 5, "{result}");
        assert!(!result.contains("private contents") && !result.contains(".env"));
    }
    assert!(found[2].contains("find_files"));
    assert!(found[3].contains("src/0/main.rs"));
    assert!(found[4].contains("binary"));
    assert!(found[5].contains("4 MB"));
    assert!(found[6].contains("3 lines") && found[7].contains("3 lines"));
}

#[tokio::test]
async fn refuses_private_paths_and_never_uses_an_outside_basename() {
    let repo = TestRepo::new();
    repo.write("sub/.env", "private contents");
    repo.write("keys/id_rsa", "private contents");
    repo.write(".gitignore", "/ignored/\n");
    repo.write("ignored/unique.txt", "private contents");
    repo.write("ignored/only.txt", "private contents");
    repo.write("src/ignored/only.txt", "do not guess");
    repo.write("src/note.txt", "do not guess");
    let outside = repo.path.parent().unwrap().join("note.txt");
    std::fs::write(&outside, "private contents").unwrap();
    let calls = [
        read("`./sub/.ENV`"),
        read("id_rsa"),
        read(r"ignored\only.txt"),
        read("../note.txt"),
        read(r"src\..\note.txt"),
        read(".git/config"),
        read(r"src\.GIT\config"),
        read("//server/share/note.txt"),
        read(outside.to_str().unwrap()),
        read("Z:/outside/note.txt"),
        ("search_code", json!({"words":"private", "path":"sub/.env"})),
        ("search_code", json!({"words":"private", "path":"ignored"})),
        ("search_code", json!({"words":"private", "path":".."})),
        ("line_history", json!({"path":"../note.txt"})),
        read("unique.txt"),
    ];
    let found = answers(repo, &calls).await;
    for (call, result) in calls.iter().zip(&found) {
        assert!(
            !result.contains("private contents") && !result.contains("do not guess"),
            "{call:?} {result}"
        );
    }
    for result in &found[..3] {
        assert!(result.contains("Do not retry"), "{result}");
    }
    assert!(found[2].contains("Git ignores"));
    assert!(found[14].contains("find_files"), "{}", found[14]);
}

#[cfg(unix)]
#[tokio::test]
async fn links_cannot_be_followed_even_when_git_remembers_the_old_file() {
    use std::os::unix::fs::symlink;
    let repo = TestRepo::new();
    repo.write("sub/inside.txt", "initial");
    repo.commit("before");
    let other = repo.path.parent().unwrap().join("other");
    std::fs::rename(repo.path.join("sub"), &other).unwrap();
    std::fs::write(other.join("inside.txt"), "hidden outside").unwrap();
    symlink(&other, repo.path.join("sub")).unwrap();
    symlink(other.join("inside.txt"), repo.path.join("link")).unwrap();
    symlink(repo.path.join("file.txt"), repo.path.join("local-link")).unwrap();
    let calls = [
        read("LINK"),
        read("local-link"),
        read("sub/inside.txt"),
        read("inside.txt"),
        read(repo.path.join("link").to_str().unwrap()),
        ("line_history", json!({"path":"inside.txt"})),
        ("search_code", json!({"path":"sub","words":"hidden"})),
    ];
    let found = answers(repo, &calls).await;
    for (call, result) in calls.iter().zip(found) {
        assert!(result.contains("outside the project"), "{call:?}: {result}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn literal_backslashes_win_and_git_reports_sensitive_names_in_full() {
    let repo = TestRepo::new();
    repo.write("src/main.rs", "nested");
    repo.write(r"src\main.rs", "literal");
    repo.write("dir:name/.env", "hidden");
    let calls = [
        read(r"src\main.rs"),
        read(repo.path.join(r"src\main.rs").to_str().unwrap()),
        ("search_code", json!({"words":"hidden"})),
    ];
    let found = answers(repo, &calls).await;
    assert!(found[0].contains("literal"));
    assert!(found[1].contains("literal"));
    assert_eq!(found[2], "0 lines:\n");
}

#[tokio::test]
async fn warns_on_the_second_consecutive_failure_even_across_rounds() {
    let first = chat_calls(&[read("missing")]);
    let second = chat_calls(&[
        read("missing"),
        read("different"),
        read("file.txt"),
        read("different"),
        ("line_history", json!({"path":"different"})),
    ]);
    let stream = "text/event-stream";
    let server = FakeServer::in_turn(vec![
        (200, stream, stream_of(&first)),
        (200, stream, stream_of(&second)),
        (200, stream, stream_of(&chat_reply("Done."))),
    ])
    .await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
    ask(&fixture, Consent::No).await.0.unwrap();
    let body = server.body(2);
    let warning = "Do not retry with the same arguments.";
    let answers: Vec<_> = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|message| message["role"] == "tool")
        .map(|message| message["content"].as_str().unwrap().contains(warning))
        .collect();
    assert_eq!(answers, [false, true, false, false, false, false]);
}

#[tokio::test]
async fn deleted_paths_keep_their_own_history() {
    let repo = TestRepo::new();
    repo.write("old.txt", "original\n");
    repo.commit("original file");
    repo.git(&["rm", "-q", "old.txt"]);
    repo.commit("removed");
    repo.write("other/old.txt", "unrelated\n");
    repo.commit("unrelated");
    let found = answers(
        repo,
        &[
            ("commits", json!({"file":"./old.txt"})),
            ("show_commit", json!({"commit":"HEAD~1","path":"old.txt"})),
        ],
    )
    .await;
    assert!(found[0].contains("original file") && !found[0].contains("unrelated"));
    assert!(found[1].contains("-original"));
}

#[tokio::test]
async fn outside_existence_does_not_change_the_answer() {
    let repo = TestRepo::new();
    let outside = repo.path.parent().unwrap().join("file.txt");
    let path = outside.to_str().unwrap();
    let git = repo.engine();
    let before = git.excerpt(path, 1, 10).await.unwrap_err();
    std::fs::write(&outside, "outside").unwrap();
    assert_eq!(git.excerpt(path, 1, 10).await.unwrap_err(), before);
}

#[tokio::test]
async fn a_templates_parent_of_the_project_does_not_exempt_a_private_file() {
    // The secret rules exempt files in a project's templates directory.
    let mut repo = TestRepo::new();
    let templates = repo.path.parent().unwrap().join("templates");
    std::fs::create_dir(&templates).unwrap();
    let project = templates.join("repo");
    std::fs::rename(&repo.path, &project).unwrap();
    repo.path = project;
    repo.write(".env", "private contents");
    let file = repo.path.join(".env");
    let error = repo
        .engine()
        .excerpt(file.to_str().unwrap(), 1, 10)
        .await
        .unwrap_err();
    assert_eq!(error.code, "ai_sensitive_file");
}
