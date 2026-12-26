//! What two conversations have in common, read from invented ones.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, answer, fixture, result, user};
use owo_git_domain::work::bonds::Bond;
use owo_git_engine::workspace::Lately;
use serde_json::{Value, json};

/// A conversation that changed one file, given by its whole path. The ids in
/// here are no single letters: any word in the small files about open
/// conversations has those.
fn edits(at: i64, file: &str, branch: &str) -> Vec<Value> {
    let id = format!("t{at}");
    let mut events = vec![
        user(at, json!("Change something")),
        answer(at - 1, &id, "Edit", json!({ "file_path": file })),
        result(at - 1, &id, "ok"),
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
    it.claude("aa1", "Sorting", &edits(20, here, "main"));
    it.claude("bb2", "Paging", &edits(18, here, "main"));
    it.claude("cc3", "Login", &edits(16, there.to_str().unwrap(), "login"));
    for id in ["aa1", "bb2", "cc3"] {
        it.open(id, "busy");
    }

    let bonds = found(&it).await;
    let names: Vec<_> = bonds.iter().map(|(name, _)| &name[..]).collect();
    assert_eq!(names, ["aa1bb2", "aa1cc3", "bb2cc3"]);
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
    std::fs::remove_file(it.home.path().join("agents/claude/sessions/bb2.json")).unwrap();
    let bonds = found(&it).await;
    assert_eq!((bonds.len(), bonds[0].1.clash), (3, false));
}

#[tokio::test]
async fn a_helper_works_for_its_conversation() {
    let it = fixture().await;
    let file = it.file("src/a.rs");
    let file = file.to_str().unwrap();
    it.claude("aa1", "Sorting", &[user(20, json!("Sort the list"))]);
    it.claude("bb2", "Paging", &edits(18, file, "main"));
    let mut helper = edits(15, file, "main");
    for event in &mut helper {
        event["isSidechain"] = json!(true);
        event["cwd"] = json!(it.repo.path);
    }
    it.write(&it.place().join("aa1/subagents/agent-h7.jsonl"), &helper);
    let bonds = found(&it).await;
    assert_eq!(bonds.len(), 1);
    assert_eq!(
        (&bonds[0].0[..], &bonds[0].1.files[..]),
        ("aa1bb2", &["src/a.rs".to_owned()][..])
    );
}

#[tokio::test]
async fn the_timeline_shows_breaks_and_the_part_that_clashes() {
    let it = fixture().await;
    let file = it.file("src/a.rs");
    let file = file.to_str().unwrap();
    let mut events = edits(200, file, "main");
    events.extend(edits(18, file, "main"));
    it.claude("aa1", "Sorting", &events);
    // This one goes on after the first one is back.
    let mut others = edits(20, file, "x");
    others.extend(edits(15, file, "x"));
    it.claude("bb2", "Paging", &others);
    it.open("aa1", "busy");

    let found = it.workspace.timeline(&it.id, Lately::Week).await.unwrap();
    let row = |id: &str| found.rows.iter().find(|one| one.row.who.id == id).unwrap();
    let (a, b) = (row("aa1"), row("bb2"));
    assert_eq!((&a.title[..], a.going, b.going), ("Sorting", true, false));
    // It rested for three hours.
    assert_eq!((a.row.busy.len(), b.row.busy.len()), (2, 1));
    // They met only after the break, although one had known the file for long.
    assert_eq!(a.row.clashes.len(), 1);
    let meeting = &a.row.clashes[0];
    assert_eq!((&meeting.with.id[..], meeting.times.len()), ("bb2", 1));
    assert!(meeting.times[0].from >= a.row.busy[1].from);
    assert_eq!(b.row.clashes[0].with.id, "aa1");
}

/// On macOS, `/tmp` is such a link, and Git reports the place behind it.
#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_a_link_leads_to_is_the_same() {
    let it = fixture().await;
    it.repo.write("src/a.rs", "x");
    it.repo.commit("feat: a");
    let link = it.home.path().join("link");
    std::os::unix::fs::symlink(&it.repo.path, &link).unwrap();
    let here = it.file("src/a.rs");
    let there = link.join("src/a.rs");
    for (id, at, file) in [("aa1", 20, here), ("bb2", 18, there)] {
        it.claude(id, id, &edits(at, file.to_str().unwrap(), "main"));
        it.open(id, "busy");
    }
    let bonds = found(&it).await;
    assert_eq!(bonds.len(), 1);
    assert_eq!((&bonds[0].0[..], bonds[0].1.clash), ("aa1bb2", true));
}
