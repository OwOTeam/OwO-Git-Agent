//! Questions that the model answers in several rounds: it looks things up, uses
//! servers of the user, and proposes commands of Git.
#![allow(clippy::unwrap_used)]

mod common;
#[path = "asking/paths.rs"]
mod paths;
#[path = "asking/reasons.rs"]
mod reasons;

use common::TestRepo;
use common::asking::{ask, ask_while, chat_calls, chat_server, fixture, results};
use common::server::{FakeServer, chat_reply, stream_of};
use owo_git_domain::chat::{Consent, Question};
use owo_git_domain::task::Outcome;
use owo_git_engine::workspace::ProviderChange;
use serde_json::{Value, json};

fn responses_call(name: &str, input: &Value) -> Vec<Value> {
    let thought =
        json!({ "type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "x" });
    let call = json!({ "type": "function_call", "id": "fc_1", "call_id": "call_0", "name": name,
        "arguments": input.to_string() });
    vec![
        json!({ "type": "response.created" }),
        json!({ "type": "response.output_item.done", "item": thought }),
        json!({ "type": "response.output_item.done", "item": call }),
        json!({ "type": "response.completed", "response": { "usage": { "input_tokens": 10, "output_tokens": 2 } } }),
    ]
}

fn responses_reply(text: &str) -> Vec<Value> {
    vec![
        json!({ "type": "response.output_text.delta", "delta": text }),
        json!({ "type": "response.completed", "response": { "usage": { "input_tokens": 20, "output_tokens": 3 } } }),
    ]
}

fn claude(blocks: &[(Value, Value)], stop: &str, input: u64, output: u64) -> Vec<Value> {
    let mut events = vec![json!({ "type": "message_start", "message": {
        "id": "msg_1", "type": "message", "role": "assistant", "model": "test-model", "content": [],
        "stop_reason": null, "stop_sequence": null, "stop_details": null, "container": null,
        "context_management": null, "diagnostics": null,
        "usage": { "input_tokens": input, "output_tokens": 0 } } })];
    for (at, (block, delta)) in blocks.iter().enumerate() {
        events.push(json!({ "type": "content_block_start", "index": at, "content_block": block }));
        for delta in delta.as_array().unwrap() {
            events.push(json!({ "type": "content_block_delta", "index": at, "delta": delta }));
        }
        events.push(json!({ "type": "content_block_stop", "index": at }));
    }
    events.push(json!({ "type": "message_delta", "context_management": null,
        "delta": { "stop_reason": stop, "stop_sequence": null, "stop_details": null, "container": null },
        "usage": { "output_tokens": output } }));
    events.push(json!({ "type": "message_stop" }));
    events
}

#[tokio::test]
async fn every_wire_format_looks_something_up_and_goes_on() {
    let input = json!({ "path": "src/x.rs", "first": 2, "last": 3 });
    let claude_call = claude(
        &[
            (
                json!({ "type": "thinking", "thinking": "", "signature": "" }),
                json!([{ "type": "signature_delta", "signature": "signed" }]),
            ),
            (
                json!({ "type": "tool_use", "id": "call_0", "name": "read_file", "input": {} }),
                json!([{ "type": "input_json_delta", "partial_json": input.to_string() }]),
            ),
        ],
        "tool_use",
        10,
        2,
    );
    let claude_reply = claude(
        &[(
            json!({ "type": "text", "text": "", "citations": null }),
            json!([{ "type": "text_delta", "text": "Because." }]),
        )],
        "end_turn",
        20,
        3,
    );
    let mut chat_last = chat_reply("Because.");
    chat_last[2]["usage"] = json!({ "prompt_tokens": 20, "completion_tokens": 3 });
    let calls = [("read_file", input.clone())];
    for (provider, first, second) in [
        ("deepseek", chat_calls(&calls), chat_last.clone()),
        ("ollama", chat_calls(&calls), chat_last),
        (
            "openai",
            responses_call("read_file", &input),
            responses_reply("Because."),
        ),
        ("anthropic", claude_call, claude_reply),
    ] {
        let stream = "text/event-stream";
        let server = FakeServer::in_turn(vec![
            (200, stream, stream_of(&first)),
            (200, stream, stream_of(&second)),
        ])
        .await;
        let repo = TestRepo::new();
        repo.write("src/x.rs", "one\ntwo\nthree\nfour\n");
        let fixture = fixture(repo, provider, &server.url).await;
        let (answer, _, _) = ask(&fixture, Consent::No).await;
        let answer = answer.unwrap_or_else(|error| panic!("{provider}: {error}"));
        assert!(answer.text.ends_with("Because."), "{provider}");
        // Both requests are paid for.
        let tokens = answer.source.tokens.unwrap();
        assert_eq!((tokens.prompt(), tokens.output), (30, 5), "{provider}");
        assert_eq!(answer.used.len(), 1);
        assert_eq!(answer.used[0].about, "src/x.rs · 2–3");
        assert_eq!(answer.used[0].outcome, Outcome::Done);
        let chat = fixture
            .workspace
            .chat(&fixture.id, &answer.chat.id)
            .unwrap();
        assert_eq!(chat.messages[1].used, answer.used);

        let body = server.body(1);
        let text = body.to_string();
        let result = r"Lines 2 to 3 of 4:\n2\ttwo\n3\tthree\n";
        assert!(text.contains(result), "{provider}: {text}");
        match provider {
            "deepseek" => {
                let said = &body["messages"][2];
                assert_eq!(said["reasoning_content"], "I need the file");
                assert_eq!(said["tool_calls"][0]["id"], "call_0");
                assert_eq!(body["messages"][3]["tool_call_id"], "call_0");
            }
            // Others do not know the field, and some refuse it.
            "ollama" => assert!(!text.contains("reasoning_content")),
            "openai" => {
                let input = body["input"].as_array().unwrap();
                assert_eq!(input[1]["encrypted_content"], "x");
                assert_eq!(input[2]["type"], "function_call");
                assert_eq!(input[3]["type"], "function_call_output");
                assert_eq!(body["store"], false);
                assert_eq!(body["tools"][0]["type"], "function");
            }
            _ => {
                let said = &body["messages"][1]["content"];
                assert_eq!(said[0]["signature"], "signed");
                assert_eq!(said[1]["type"], "tool_use");
                let result = &body["messages"][2]["content"][0];
                assert_eq!(result["tool_use_id"], "call_0");
            }
        }
    }
}

#[tokio::test]
async fn looks_only_at_what_belongs_to_the_project() {
    let calls = [
        ("read_file", json!({ "path": ".env" })),
        ("read_file", json!({ "path": "private/notes.txt" })),
        ("read_file", json!({ "path": "../outside.txt" })),
        ("read_file", json!({ "path": "config.py" })),
        ("search_code", json!({ "words": "HUNTER" })),
        ("find_files", json!({ "words": "NOTES" })),
        ("commits", json!({ "words": "base" })),
        ("show_commit", json!({ "commit": "HEAD" })),
        (
            "line_history",
            json!({ "path": "file.txt", "first": 2, "last": 2 }),
        ),
        ("search_code", json!({ "words": "(", "pattern": true })),
        ("no_such_tool", json!({})),
        ("commits", json!({ "words": "--output=evil" })),
    ];
    let server = chat_server(&calls).await;
    let repo = TestRepo::new();
    repo.write(".env", "PASSWORD=hunter2\n");
    repo.write(".gitignore", "private/\n");
    repo.write("private/notes.txt", "hunter2\n");
    repo.write("config.py", "token = \"abcdefghijkl\"\nname = 'hunter'\n");
    repo.commit("settings");
    std::fs::write(repo.path.join("../outside.txt"), "hunter2").unwrap();
    let fixture = fixture(repo, "ollama", &server.url).await;
    let (answer, _, _) = ask(&fixture, Consent::No).await;
    let answer = answer.unwrap();
    let found = results(&server);
    assert_eq!(found.len(), calls.len());
    for private in &found[..3] {
        assert!(!private.contains("hunter2"), "{private}");
    }
    assert!(found[3].contains("[[SECRET_1]]") && !found[3].contains("abcdefghijkl"));
    assert_eq!(found[4], "1 lines:\nconfig.py:2:name = 'hunter'");
    assert!(found[5].starts_with("0 files"), "{}", found[5]);
    assert!(found[6].contains("base (Test"), "{}", found[6]);
    assert!(found[7].contains("settings") && found[7].contains("+name = 'hunter'"));
    assert!(found[7].contains("not_shown") && !found[7].contains("hunter2"));
    assert!(
        found[8].starts_with("Lines 2 to 2 of 3:\n["),
        "{}",
        found[8]
    );
    assert!(found[8].ends_with("]\n2\tb\n"), "{}", found[8]);
    let outcomes: Vec<Outcome> = answer.used.iter().map(|used| used.outcome).collect();
    let (done, failed) = (Outcome::Done, Outcome::Failed);
    let refused = Outcome::Refused;
    assert_eq!(
        outcomes,
        [
            refused, failed, failed, done, done, done, done, done, done, failed, failed, done
        ]
    );
    assert!(!fixture.repo.path.join("evil").exists());
}

#[tokio::test]
async fn a_command_is_shown_first_and_carried_out_after_a_yes() {
    let calls = [
        (
            "propose_git",
            json!({ "args": ["git", "switch", "-c", "fix/login"] }),
        ),
        (
            "propose_git",
            json!({ "args": ["rebase", "-x", "touch evil", "main"] }),
        ),
    ];
    let server = chat_server(&calls).await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;

    let (answer, questions, changed) = ask(&fixture, Consent::Once).await;
    let answer = answer.unwrap();
    assert!(changed);
    // The second one was not even shown.
    let [
        Question::Git {
            command, rehearsal, ..
        },
    ] = &questions[..]
    else {
        panic!("{questions:?}");
    };
    assert_eq!(command, "git switch -c fix/login");
    let rehearsal = rehearsal.as_ref().unwrap();
    assert_eq!(rehearsal.after.branch.as_deref(), Some("fix/login"));
    assert_eq!(fixture.repo.git(&["branch", "--show-current"]), "fix/login");
    let found = results(&server);
    assert!(
        found[0].contains("\"branch\": \"fix/login\""),
        "{}",
        found[0]
    );
    assert!(found[1].contains("`-x`"), "{}", found[1]);
    assert_eq!(answer.used[1].outcome, Outcome::Failed);
}

#[tokio::test]
async fn only_what_the_user_has_seen_is_carried_out() {
    let more = |repo: &TestRepo| {
        repo.git(&["switch", "-q", "topic"]);
        repo.write("more.txt", "more\n");
        repo.commit("more");
        repo.git(&["switch", "-q", "main"]);
    };
    let another_stash = |repo: &TestRepo| {
        repo.write("file.txt", "newer\n");
        repo.git(&["stash", "push", "-q"]);
    };
    let stage = |repo: &TestRepo| {
        repo.write("file.txt", "other words\n");
        repo.git(&["add", "file.txt"]);
    };
    // Others may work in the same folder, as long as it makes no difference.
    let elsewhere = |repo: &TestRepo| repo.write("unrelated.txt", "x\n");
    let commit = &["commit", "-m", "x"][..];
    type Change<'a> = &'a dyn Fn(&TestRepo);
    let cases: [(&[&str], Change, Outcome); 7] = [
        (&["merge", "topic"], &more, Outcome::Failed),
        (&["merge", "topic"], &elsewhere, Outcome::Done),
        (
            &["stash", "drop", "stash@{0}"],
            &another_stash,
            Outcome::Failed,
        ),
        (&["stash", "drop", "stash@{0}"], &|_| (), Outcome::Done),
        (commit, &stage, Outcome::Failed),
        (commit, &elsewhere, Outcome::Done),
        (&["push", "origin", "topic"], &more, Outcome::Failed),
    ];
    for (rehearses, (args, change, outcome)) in cases.into_iter().enumerate() {
        let server = chat_server(&[("propose_git", json!({ "args": args }))]).await;
        let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
        // It is the same without the preview.
        let mut settings = fixture.workspace.settings();
        settings.rehearse.on = rehearses % 2 == 0;
        fixture.workspace.save_settings(settings).unwrap();
        let repo = &fixture.repo;
        repo.with_remote();
        repo.git(&["switch", "-q", "-c", "topic"]);
        repo.write("topic.txt", "topic\n");
        repo.commit("topic");
        repo.git(&["switch", "-q", "main"]);
        repo.write("file.txt", "kept\n");
        repo.git(&["stash", "push", "-q"]);
        repo.write("file.txt", "staged\n");
        repo.git(&["add", "file.txt"]);
        if args[0] != "commit" {
            repo.git(&["reset", "-q", "--hard"]);
        }
        let state = || repo.git(&["for-each-ref"]) + &repo.git(&["stash", "list"]);
        let before = std::cell::RefCell::new(String::new());
        let meanwhile = || {
            change(repo);
            before.replace(state());
        };
        let (answer, questions, _) = ask_while(&fixture, Consent::Once, meanwhile).await;
        assert_eq!(questions.len(), 1, "{args:?}");
        assert_eq!(answer.unwrap().used[0].outcome, outcome, "{args:?}");
        assert_eq!(
            results(&server)[0].contains("Look again"),
            outcome == Outcome::Failed
        );
        assert_eq!(
            state() == *before.borrow(),
            outcome == Outcome::Failed,
            "{args:?}"
        );
    }
}

#[tokio::test]
async fn a_no_changes_nothing_and_a_failure_is_reported() {
    let calls = [(
        "propose_git",
        json!({ "args": ["reset", "--hard", "HEAD"] }),
    )];
    let server = chat_server(&calls).await;
    let refused = fixture(TestRepo::new(), "ollama", &server.url).await;
    refused.repo.write("file.txt", "work\n");
    let (answer, questions, changed) = ask(&refused, Consent::No).await;
    assert_eq!((questions.len(), changed), (1, false));
    assert_eq!(answer.unwrap().used[0].outcome, Outcome::Refused);
    assert_eq!(refused.repo.read("file.txt"), "work\n");

    // Without the preview it still asks, and a backup is made.
    let mut settings = refused.workspace.settings();
    settings.rehearse.on = false;
    refused.workspace.save_settings(settings).unwrap();
    let server = chat_server(&calls).await;
    let agreed = refused;
    let change = ProviderChange {
        name: None,
        base_url: server.url.clone(),
        model: "test-model".to_owned(),
        key: None,
    };
    agreed
        .workspace
        .save_provider("ollama", change)
        .await
        .unwrap();
    let (answer, questions, _) = ask(&agreed, Consent::Once).await;
    assert!(matches!(
        &questions[..],
        [Question::Git {
            rehearsal: None,
            ..
        }]
    ));
    assert_eq!(answer.unwrap().used[0].outcome, Outcome::Done);
    assert_eq!(agreed.repo.read("file.txt"), "a\nb\nc\n");
    assert!(!agreed.repo.engine().backups().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_model_without_tools_answers_from_the_overview() {
    let refused = json!({ "error": { "message": "test-model does not support tools" } });
    let server = FakeServer::in_turn(vec![
        (400, "application/json", refused.to_string()),
        (200, "text/event-stream", stream_of(&chat_reply("Because."))),
    ])
    .await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
    let (answer, _, _) = ask(&fixture, Consent::No).await;
    assert_eq!(answer.unwrap().text, "Because.");
    assert!(server.body(0).get("tools").is_some());
    assert!(server.body(1).get("tools").is_none());
}

#[tokio::test]
async fn a_model_that_never_ends_is_told_to_answer() {
    let calls = chat_calls(&[("find_files", json!({}))]);
    let server = FakeServer::streaming(&calls).await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
    let (answer, _, _) = ask(&fixture, Consent::No).await;
    // What it said on the way is still worth something.
    assert!(answer.unwrap().text.starts_with("Let me look."));
    let (_, body) = server.last_request();
    assert!(body.to_string().contains("No more tools for this question"));
    assert!(server.requests.lock().unwrap().len() < 20);
}
