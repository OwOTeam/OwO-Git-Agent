//! What two conversations have in common, read from invented ones.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, answer, fixture, result, user};
use owo_git_domain::work::bonds::Bond;
use serde_json::{Value, json};

/// A conversation that changed one file, given by its whole path.
fn edits(at: i64, file: &str, branch: &str) -> Vec<Value> {
    let mut events = vec![
        user(at, json!("Change something")),
        answer(at - 1, "t1", "Edit", json!({ "file_path": file })),
        result(at - 1, "t1", "ok"),
    ];
    for event in &mut events {
        event["gitBranch"] = json!(branch);
    }
    events
}

async fn found(it: &Fixture) -> Vec<(String, Bond)> {
    let bonds = it.work().await.bonds;
    let mut found: Vec<_> = bonds
        .into_iter()
        .map(|bond| {
            let mut ids: Vec<_> = bond.between.iter().map(|party| party.id.clone()).collect();
            ids.sort();
            (ids.concat(), bond)
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

#[tokio::test]
async fn tells_a_clash_from_work_that_only_meets_later() {
    let it = fixture().await;
    it.repo.write("src/a.rs", "x");
    it.repo.commit("feat: a");
    let tree = it.home.path().join("trees/login");
    it.repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "login",
        tree.to_str().unwrap(),
    ]);
    let here = it.file("src/a.rs");
    let here = here.to_str().unwrap();
    let there = tree.join("src/a.rs");
    it.claude("a", "Sorting", &edits(20, here, "main"));
    it.claude("b", "Paging", &edits(18, here, "main"));
    it.claude("c", "Login", &edits(16, there.to_str().unwrap(), "login"));
    for id in ["a", "b", "c"] {
        it.open(id, "busy");
    }

    let bonds = found(&it).await;
    let names: Vec<_> = bonds.iter().map(|(name, _)| &name[..]).collect();
    assert_eq!(names, ["ab", "ac", "bc"]);
    let (ab, ac) = (&bonds[0].1, &bonds[1].1);
    assert_eq!((ab.clash, ab.branch.as_deref()), (true, Some("main")));
    assert_eq!(
        (&ab.files[..], &ab.apart[..]),
        (&["src/a.rs".to_owned()][..], &[][..])
    );
    assert_eq!(
        (ac.clash, ac.files.len(), &ac.apart[..]),
        (false, 0, &["src/a.rs".to_owned()][..])
    );
    // The one that needs somebody to look at it comes first.
    assert!(it.work().await.bonds[0].clash);

    // One of them is over, so nobody is disturbed any more.
    it.open("b", "idle");
    std::fs::remove_file(it.home.path().join("agents/claude/sessions/b.json")).unwrap();
    let bonds = found(&it).await;
    assert_eq!((bonds.len(), bonds[0].1.clash), (3, false));
}

#[tokio::test]
async fn a_helper_works_for_its_conversation() {
    let it = fixture().await;
    let file = it.file("src/a.rs");
    let file = file.to_str().unwrap();
    it.claude("a", "Sorting", &[user(20, json!("Sort the list"))]);
    it.claude("b", "Paging", &edits(18, file, "main"));
    let mut helper = edits(15, file, "main");
    for event in &mut helper {
        event["isSidechain"] = json!(true);
        event["cwd"] = json!(it.repo.path);
    }
    it.write(&it.place().join("a/subagents/agent-h7.jsonl"), &helper);
    let bonds = found(&it).await;
    assert_eq!(bonds.len(), 1);
    assert_eq!(
        (&bonds[0].0[..], &bonds[0].1.files[..]),
        ("ab", &["src/a.rs".to_owned()][..])
    );
}
