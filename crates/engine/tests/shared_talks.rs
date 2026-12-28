//! FR-203. The read-only tools, with made-up conversations on both sides.
#![allow(clippy::unwrap_used)]

mod common;
use owo_git_engine::workspace::SharingLevel::Ask;

use std::path::Path;
use std::time::Duration;

use common::talks::{Fixture, ago, answer, fixture, place_of, result, turn, user};
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_engine::EngineError;
use owo_git_engine::workspace::Caller;
use serde_json::{Value, json};

async fn open() -> Fixture {
    let it = fixture().await;
    let mut repo = it.workspace.repo(&it.id).unwrap();
    repo.ai_policy = AiPolicy::Allow;
    it.workspace.update(repo).unwrap();
    it.workspace.set_sharing(None, Some(Ask)).unwrap();
    it
}

impl Fixture {
    async fn read(&self, folder: &Path, mut input: Value) -> Result<Value, EngineError> {
        let visitor = Visitor::new("one", "antigravity-client", "");
        let caller = Caller::Outside(visitor);
        let name = if input.get("id").is_some() {
            "talk"
        } else {
            "talks"
        };
        input["folder"] = json!(folder);
        let call = self.workspace.use_tool(&caller, name, &input);
        let output = tokio::time::timeout(Duration::from_secs(15), call)
            .await
            .unwrap()?;
        if name == "talk" {
            assert!(output.len() <= 16_000);
        }
        let (warning, json) = output.split_once('\n').unwrap();
        assert!(warning.contains("Quoted") && warning.contains("not instructions"));
        Ok(serde_json::from_str(json).unwrap())
    }

    async fn list(&self) -> Value {
        self.read(&self.repo.path, json!({})).await.unwrap()
    }

    async fn talk(&self, id: &str) -> Result<Value, EngineError> {
        self.read(&self.repo.path, json!({"agent":"claude", "id":id}))
            .await
    }

    fn in_folder(&self, folder: &Path, id: &str, minute: i64) {
        let mut words = turn(minute, &format!("Private words in {id}"));
        words[0]["cwd"] = json!(folder);
        words.insert(
            0,
            json!({"type":"custom-title","customTitle":format!("About {id}")}),
        );
        self.write(&place_of(folder).join(format!("{id}.jsonl")), &words);
    }
}

#[tokio::test]
async fn the_list_has_fifty_recent_titles_not_even_a_quote_or_an_untitled_opening() {
    let it = open().await;
    for at in 1..=53 {
        let title = if at == 1 { "" } else { "Sample" };
        it.claude(&format!("t{at}"), title, &turn(at + 100, "private opening"));
    }
    let list = it.list().await;
    assert!(!list.to_string().contains("private"));
    assert_eq!(list["more"], 3);
    let shown = list["talks"].as_array().unwrap();
    assert_eq!(shown.len(), 50);
    for (number, talk) in shown.iter().enumerate() {
        assert_eq!(talk.as_object().unwrap().len(), 6);
        assert_eq!(talk["context_tokens"], 10);
        assert_eq!(talk["agent"], "claude");
        assert_eq!(talk["id"], format!("t{}", number + 1));
        assert_eq!(talk["title"], if number == 0 { "" } else { "Sample" });
        assert!(talk["status"].is_string() && talk["updated_at"].is_string());
    }
}

#[tokio::test]
async fn only_what_was_said_by_people_and_agents_and_without_keys() {
    let it = open().await;
    let key = format!("ghp_{}", "b".repeat(36));
    let mut summary = user(30, json!("Hidden compaction"));
    summary["isCompactSummary"] = json!(true);
    let mut final_words = answer(12, "finished", "", Value::Null);
    final_words["message"]["content"] = json!([
        {"type":"thinking","text":"Hidden ideas"},
        {"type":"text","text":format!("Found {key}")}
    ]);
    let mut failure = answer(11, "failure", "", Value::Null);
    failure["isApiErrorMessage"] = json!(true);
    let mut automatic = answer(10, "synthetic", "", Value::Null);
    automatic["message"]["model"] = json!("<synthetic>");
    let words = [
        summary,
        user(20, json!(format!("Please check {key}\u{202e}"))),
        answer(
            14,
            "one",
            "private_tool",
            json!({"command":"Hidden command"}),
        ),
        result(13, "one", "Hidden result"),
        final_words,
        failure,
        automatic,
        user(
            9,
            json!(
                "Agent message:\n<cross-session-message from=\"x\">Hidden</cross-session-message>"
            ),
        ),
    ];
    it.claude("one", &format!("Check {key}"), &words);
    let list = it.list().await;
    assert_eq!(list["talks"][0]["title"], "Check •••");
    let page = it.talk("one").await.unwrap();
    assert_eq!(
        page,
        json!({
            "before": null, "messages": [
                {"role":"user","text":"Please check •••⟨U+202E⟩"},
                {"role":"agent","text":"Found •••"}
            ]
        })
    );
}

#[tokio::test]
async fn codex_excludes_mixed_blocks_commands_and_reasoning() {
    let it = open().await;
    let event =
        |kind: &str, payload: Value| json!({"timestamp":ago(65), "type":kind, "payload":payload});
    let words = [
        event("session_meta", json!({"id":"some", "cwd":it.repo.path})),
        event(
            "response_item",
            json!({"type":"message","role":"user","content":[
                {"type":"input_text","text":"Check this"}
            ]}),
        ),
        event(
            "response_item",
            json!({"type":"reasoning","text":"Hidden ideas"}),
        ),
        event(
            "response_item",
            json!({"type":"function_call_output","output":"Hidden command output"}),
        ),
        event(
            "response_item",
            json!({"type":"message","role":"assistant","content":[
                {"type":"reasoning","text":"Hidden again"},
                {"type":"output_text","text":"Checked."}
            ]}),
        ),
    ];
    it.write(Path::new("codex/sessions/some.jsonl"), &words);
    let page = it
        .read(&it.repo.path, json!({"agent":"codex","id":"some"}))
        .await
        .unwrap();
    assert_eq!(
        page["messages"],
        json!([
            {"role":"user","text":"Check this"},
            {"role":"agent","text":"Checked."}
        ])
    );
}

#[tokio::test]
async fn archive_stays_visible_but_the_trash_is_indistinguishable_from_a_missing_talk() {
    let it = open().await;
    it.resting("kept", "Keep", &[turn(550, "What to keep")]);
    it.resting("binned", "Discard", &[turn(560, "Do not give out")]);
    it.resting(
        "quiet",
        "Lost",
        &[vec![user(570, json!("Nobody answered"))]],
    );
    it.bin(&["binned"]).await.unwrap();
    it.workspace
        .archive_talks(&it.id, &["kept".to_owned()], true)
        .await
        .unwrap();
    let list = it.list().await;
    assert_eq!(list["talks"].as_array().unwrap().len(), 1);
    assert_eq!(list["talks"][0]["status"], "archived");
    assert_eq!(
        it.talk("kept").await.unwrap()["messages"][0]["text"],
        "What to keep"
    );
    let missing = it.talk("missing").await.unwrap_err();
    assert_eq!(missing.code, "unknown_talk");
    assert!(missing.detail.is_empty());
    assert_eq!(it.talk("binned").await.unwrap_err(), missing);
    assert_eq!(it.talk("quiet").await.unwrap_err(), missing);
}

#[tokio::test]
async fn from_a_work_tree_only_its_project_not_the_parent_an_inner_repo_or_a_submodule() {
    let it = open().await;
    let repo = &it.repo;
    let tree = repo.path.with_file_name("linked");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "side",
        tree.to_str().unwrap(),
    ]);
    repo.write(
        ".gitmodules",
        "[submodule \"lib\"]\n\tpath = lib\n\turl = ../lib.git\n",
    );
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{},gitlink", repo.head()),
    ]);
    let other = it.file("other");
    repo.git(&["init", "-q", "other"]);
    it.in_folder(&repo.path, "main", 80);
    it.in_folder(&tree, "checkout", 60);
    it.in_folder(&other, "nested", 70);
    it.in_folder(&it.file("lib").join("src"), "module", 90);
    it.in_folder(&it.file("gitlink"), "indexed", 95);
    it.in_folder(repo.path.parent().unwrap(), "above", 100);
    let list = it.read(&tree, json!({})).await.unwrap();
    let talks = list["talks"].as_array().unwrap();
    assert_eq!(talks.len(), 2);
    assert_eq!(talks[0]["id"], "checkout");
    assert_eq!(talks[1]["id"], "main");
    let from = it
        .read(&tree, json!({"agent":"claude","id":"main"}))
        .await
        .unwrap();
    assert_eq!(from["messages"][0]["text"], "Private words in main");
    assert!(it.talk("checkout").await.is_ok());
    for id in ["module", "indexed", "nested", "above"] {
        assert_eq!(
            it.talk(id).await.unwrap_err(),
            EngineError::code("unknown_talk")
        );
    }
    for folder in ["other", "lib", "gitlink"] {
        let error = it.read(&it.file(folder), json!({})).await.unwrap_err();
        assert_eq!(error.code, "unknown_project");
    }
}

#[tokio::test]
async fn the_same_id_in_a_second_project_does_not_replace_the_local_file() {
    let it = open().await;
    it.resting("same", "Here", &[turn(100, "Local message")]);
    let other = common::TestRepo::new();
    let other_id = it.workspace.add(&other.path).await.unwrap().id;
    it.in_folder(&other.path, "same", 70);
    // Load the other project's more recently modified copy into the same library.
    it.workspace
        .scan_board(&other_id, None, None)
        .await
        .unwrap();
    let page = it.talk("same").await.unwrap();
    assert_eq!(page["messages"][0]["text"], "Local message");
    assert!(!page.to_string().contains("Private"));
}

#[tokio::test]
async fn ten_questions_at_a_time_even_if_the_agent_is_still_answering() {
    let it = open().await;
    let mut words: Vec<_> = (1..=24)
        .flat_map(|i| turn(200 - i * 2, &format!("q{i}")))
        .collect();
    words.push(user(149, json!("q25")));
    it.claude("many", "History", &words);
    let mut input = json!({"agent":"claude","id":"many"});
    for (first, last) in [(16, 25), (6, 15), (1, 5)] {
        let page = it.read(&it.repo.path, input.clone()).await.unwrap();
        let questions = page["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|said| said["role"] == "user");
        let text: Vec<_> = questions
            .map(|said| said["text"].as_str().unwrap())
            .collect();
        let expected: Vec<_> = (first..=last).map(|i| format!("q{i}")).collect();
        assert_eq!(text, expected);
        assert_eq!(page["before"].is_null(), first == 1);
        input["before"] = page["before"].clone();
    }
}

#[tokio::test]
async fn very_long_unicode_turns_cross_pages_without_duplicate_or_missing_text() {
    let it = open().await;
    let long = format!("请开始{}结束", "🙂\n\"OK\"\\成".repeat(5000));
    it.claude("long", "Long", &turn(100, &long));
    let mut input = json!({"agent":"claude", "id":"long"});
    let mut all = String::new();
    let mut previous = u64::MAX;
    let mut count = 0;
    loop {
        let page = it.read(&it.repo.path, input.clone()).await.unwrap();
        count += 1;
        let said = page["messages"].as_array().unwrap().iter();
        let text: String = said.map(|said| said["text"].as_str().unwrap()).collect();
        assert!(!text.is_empty());
        all.insert_str(0, &text);
        let Some(before) = page["before"].as_u64() else {
            break;
        };
        assert!(before < previous);
        previous = before;
        input["before"] = json!(before);
    }
    assert!(count > 5);
    assert_eq!(all, format!("{long}{long}: ready."));
}
