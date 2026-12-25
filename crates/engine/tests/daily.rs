//! Everyday work: staging, committing, branches, stashes, remotes.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::model::{AiPolicy, Language, Settings};
use owo_git_domain::status::ChangeKind;
use owo_git_engine::git::{Integration, LogQuery, PushMode};
use owo_git_engine::store::{Home, scan_for_repositories};
use owo_git_engine::workspace::Workspace;

fn names(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

#[tokio::test]
async fn stages_single_hunks_and_refuses_outdated_ones() {
    let repo = TestRepo::empty();
    let lines: Vec<String> = (1..=30).map(|n| format!("{n}\n")).collect();
    repo.write("n.txt", &lines.concat());
    repo.commit("numbers");
    let edited = lines
        .concat()
        .replace("\n2\n", "\ntwo\n")
        .replace("\n29\n", "\ntwenty-nine\n");
    repo.write("n.txt", &edited);

    let git = repo.engine();
    let diff = git.file_diff("n.txt", false, false).await.unwrap();
    assert_eq!(diff.hunks.len(), 2);
    let second = &diff.hunks[1].fingerprint;
    git.apply_hunk("n.txt", second, false).await.unwrap();
    let staged = repo.git(&["diff", "--cached"]);
    assert!(staged.contains("+twenty-nine") && !staged.contains("+two\n"));

    let error = git.apply_hunk("n.txt", second, false).await.unwrap_err();
    assert_eq!(error.code, "git_outdated_view");
    // A new file that was just deleted: the list still has it for a moment.
    let gone = git.file_diff("gone.txt", false, true).await.unwrap();
    assert!(gone.hunks.is_empty() && !gone.binary);
    let staged = git.file_diff("n.txt", true, false).await.unwrap();
    git.apply_hunk("n.txt", &staged.hunks[0].fingerprint, true)
        .await
        .unwrap();
    assert_eq!(repo.git(&["diff", "--cached"]), "");
}

#[tokio::test]
async fn unusual_names_are_taken_literally() {
    let repo = TestRepo::new();
    // The pattern is a name, too. Windows allows fewer characters in names.
    let (pattern, odd) = if cfg!(windows) {
        let odd = ["-n", "[ab].txt", "a.txt", "ä ö/中文 文件.txt", "!b.txt"];
        ("[ab].txt", odd)
    } else {
        let odd = ["-n", ":(glob)*", "*.txt", "ä ö/中文 文件.txt", "a\"b.txt"];
        ("*.txt", odd)
    };
    for name in odd {
        repo.write(name, "1\n");
    }
    let git = repo.engine();
    let status = git.status().await.unwrap();
    assert_eq!(status.unstaged.len(), odd.len());
    // It must not stage the other text files.
    git.stage(&names(&[pattern])).await.unwrap();
    assert_eq!(git.status().await.unwrap().staged.len(), 1);
    git.stage(&names(&odd)).await.unwrap();
    assert_eq!(git.status().await.unwrap().staged.len(), odd.len());
    git.commit("odd names", false).await.unwrap();
    let detail = git.commit_detail("HEAD").await.unwrap();
    assert_eq!(detail.files.len(), odd.len());
    let diff = git
        .commit_diff("HEAD", "ä ö/中文 文件.txt", None)
        .await
        .unwrap();
    assert_eq!(diff.hunks.len(), 1);

    for path in ["../secret", "/etc/passwd", ".git/config", ""] {
        let error = git.file_diff(path, false, true).await.unwrap_err();
        assert_eq!(error.code, "bad_path", "{path}");
    }
}

#[tokio::test]
async fn discarded_work_can_be_brought_back() {
    let repo = TestRepo::new();
    repo.write("file.txt", "a\nprecious\nc\n");
    repo.write("draft/note.txt", "idea\n");
    let git = repo.engine();
    let trash = git
        .discard(&names(&["file.txt"]), &names(&["draft/note.txt"]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(trash.join("draft/note.txt")).unwrap(),
        "idea\n"
    );

    let backup = git.backups().await.unwrap().remove(0);
    assert_eq!(backup.action, "discard");
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(repo.read("file.txt"), "a\nprecious\nc\n");
}

#[tokio::test]
async fn first_commit_amend_and_history() {
    let repo = TestRepo::empty();
    let git = repo.engine();
    assert!(
        git.log(&LogQuery {
            limit: 5,
            ..LogQuery::default()
        })
        .await
        .unwrap()
        .is_empty()
    );
    repo.write("a", "1\n");
    git.stage(&names(&["a"])).await.unwrap();
    git.unstage(&names(&["a"])).await.unwrap();
    assert_eq!(
        git.status().await.unwrap().unstaged[0].kind,
        ChangeKind::Untracked
    );
    git.stage(&names(&["a"])).await.unwrap();
    assert_eq!(
        git.commit("  \n", false).await.unwrap_err().code,
        "empty_message"
    );
    let first = git.commit("feat: 第一次提交\n\n正文", false).await.unwrap();
    assert_eq!(
        git.commit("again", false).await.unwrap_err().code,
        "git_nothing_to_commit"
    );
    git.commit("feat: better", true).await.unwrap();
    assert_eq!(git.backups().await.unwrap()[0].commit, first);

    let detail = git.commit_detail(&first).await.unwrap();
    assert_eq!(detail.message, "feat: 第一次提交\n\n正文");
    assert_eq!(detail.files[0].kind, ChangeKind::Added);
    let query = LogQuery {
        search: Some("BETTER".to_owned()),
        limit: 5,
        ..LogQuery::default()
    };
    assert_eq!(git.log(&query).await.unwrap().len(), 1);
}

#[tokio::test]
async fn history_pages_fit_together_or_say_that_they_do_not() {
    let repo = TestRepo::new();
    for number in 1..=4 {
        repo.write("n.txt", &format!("{number}\n"));
        repo.commit(&format!("commit {number}"));
    }
    let git = repo.engine();
    let query = LogQuery {
        all: true,
        limit: 2,
        ..LogQuery::default()
    };
    let first = git.log_page(&query, None).await.unwrap();
    let second = git
        .log_page(&query, first.next_cursor.as_deref())
        .await
        .unwrap();
    let third = git
        .log_page(&query, second.next_cursor.as_deref())
        .await
        .unwrap();
    let subjects: Vec<&str> = [&first, &second, &third]
        .iter()
        .flat_map(|page| page.commits.iter().map(|commit| commit.subject.as_str()))
        .collect();
    assert_eq!(
        subjects,
        ["commit 4", "commit 3", "commit 2", "commit 1", "base"]
    );
    assert_eq!(third.next_cursor, None);

    // A new commit would shift the pages.
    repo.write("n.txt", "5\n");
    repo.commit("commit 5");
    let late = git.log_page(&query, first.next_cursor.as_deref()).await;
    assert_eq!(late.unwrap_err().code, "cursor_expired");
    let broken = git.log_page(&query, Some("x.y")).await;
    assert_eq!(broken.unwrap_err().code, "cursor_expired");
}

#[tokio::test]
async fn branches_and_stashes() {
    let repo = TestRepo::new();
    let git = repo.engine();
    for bad in ["-d", "a b", "x..y", ""] {
        assert_eq!(
            git.create_branch(bad, None).await.unwrap_err().code,
            "git_bad_name",
            "{bad}"
        );
    }
    git.create_branch("feat/x", Some("main")).await.unwrap();
    repo.write("x.txt", "1\n");
    repo.commit("only here");
    let lost = repo.head();
    git.switch("main", false).await.unwrap();
    assert_eq!(
        git.delete_branch("feat/x", false).await.unwrap_err().code,
        "git_branch_unmerged"
    );
    git.delete_branch("feat/x", true).await.unwrap();
    let backup = git.backups().await.unwrap().remove(0);
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(repo.git(&["rev-parse", "feat/x"]), lost);

    assert_eq!(
        git.stash("nothing").await.unwrap_err().code,
        "git_nothing_to_commit"
    );
    repo.write("file.txt", "a\nstashed\nc\n");
    repo.write("untracked.txt", "1\n");
    git.stash("later").await.unwrap();
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    assert!(git.stashes().await.unwrap()[0].message.contains("later"));
    git.unstash(0).await.unwrap();
    assert_eq!(repo.read("file.txt"), "a\nstashed\nc\n");
    assert!(git.stashes().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_stash_that_conflicts_is_kept() {
    let repo = TestRepo::new();
    let git = repo.engine();
    repo.write("file.txt", "a\nstashed\nc\n");
    git.stash("").await.unwrap();
    repo.write("file.txt", "a\ncommitted\nc\n");
    repo.commit("other");
    assert_eq!(git.unstash(0).await.unwrap(), Integration::Conflicts);
    assert_eq!(git.conflicts().await.unwrap().files.len(), 1);
    assert_eq!(git.stashes().await.unwrap().len(), 1);
}

#[tokio::test]
async fn pull_and_push_protect_the_work_of_others() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let git = repo.engine();
    repo.colleague_pushes(&remote, "their.txt", "1\n", "theirs");
    git.pull().await.unwrap();
    assert_eq!(repo.read("their.txt"), "1\n");

    repo.write("mine.txt", "1\n");
    repo.commit("mine");
    git.push(PushMode::Normal).await.unwrap();

    repo.colleague_pushes(&remote, "their.txt", "2\n", "theirs again");
    repo.write("mine.txt", "2\n");
    repo.commit("mine again");
    assert_eq!(
        git.push(PushMode::Normal).await.unwrap_err().code,
        "git_push_rejected"
    );
    // The colleague's commit is not known here yet, so even force refuses.
    let error = git.push(PushMode::ForceWithLease).await.unwrap_err();
    assert_eq!(error.code, "git_lease_stale");
    let before = repo.head();
    assert_eq!(git.pull().await.unwrap_err().code, "git_diverged");
    assert_eq!(repo.head(), before);
    assert_eq!(git.status().await.unwrap().behind, 1);

    git.create_branch("fresh", None).await.unwrap();
    git.push(PushMode::Normal).await.unwrap();
    assert_eq!(
        git.status().await.unwrap().upstream.as_deref(),
        Some("origin/fresh")
    );
}

#[tokio::test]
async fn workspace_keeps_projects_and_never_touches_their_folders() {
    let repo = TestRepo::new();
    repo.write("src/deep/x", "1\n");
    let home = tempfile::tempdir().unwrap();
    let open = || std::sync::Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let workspace = open();
    // A folder inside the repository leads to the repository, once.
    let entry = workspace.add(&repo.path.join("src/deep")).await.unwrap();
    assert_eq!(workspace.add(&repo.path).await.unwrap(), entry);
    assert_eq!(entry.name, "repo");
    let error = workspace.add(home.path()).await.unwrap_err();
    assert_eq!(error.code, "git_not_a_repository");

    let mut changed = entry.clone();
    changed.pinned = true;
    changed.group = "Arbeit".to_owned();
    workspace.update(changed.clone()).unwrap();
    assert_eq!(open().repos(), [changed.clone()]);
    let removed = workspace.remove(&entry.id).unwrap();
    assert!(repo.path.join("file.txt").exists() && open().repos().is_empty());
    assert_eq!(workspace.restore(removed).unwrap(), changed);
    let mut forged = changed.clone();
    forged.path = "/".to_owned();
    assert_eq!(workspace.restore(forged).unwrap_err().code, "bad_request");

    let summary = workspace.summaries().await.remove(0);
    assert_eq!(
        (summary.branch.as_deref(), summary.changed),
        (Some("main"), 1)
    );
    std::fs::rename(&repo.path, repo.path.with_file_name("moved")).unwrap();
    assert_eq!(workspace.summaries().await[0].error, Some("folder_missing"));
    let missing = repo.engine().status().await.unwrap_err();
    assert_eq!(missing.code, "folder_missing");

    let settings = Settings {
        language: Some(Language::German),
        fetch_minutes: 0,
        ..Settings::default()
    };
    workspace.save_settings(settings.clone()).unwrap();
    assert_eq!(open().settings(), settings);
}

#[cfg(unix)]
#[tokio::test]
async fn a_remote_that_does_not_answer_does_not_block_a_commit() {
    let repo = TestRepo::new();
    repo.git(&["remote", "add", "origin", "ext::sleep 30"]);
    repo.git(&["config", "protocol.ext.allow", "always"]);
    let home = tempfile::tempdir().unwrap();
    let workspace = std::sync::Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let id = workspace.add(&repo.path).await.unwrap().id;
    let fetch = tokio::spawn({
        let (workspace, id) = (workspace.clone(), id.clone());
        async move { workspace.fetch(&id, true).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(!fetch.is_finished());
    repo.write("file.txt", "changed\n");
    let work = async {
        let (git, _guard) = workspace.git_exclusive(&id).await.unwrap();
        git.stage(&names(&["file.txt"])).await.unwrap();
        git.commit("not blocked", false).await.unwrap();
    };
    let limit = std::time::Duration::from_secs(5);
    tokio::time::timeout(limit, work).await.unwrap();
    fetch.abort();
}

#[tokio::test]
async fn a_damaged_list_is_reported_and_not_overwritten() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("projects.json");
    std::fs::write(&file, "{ broken").unwrap();
    let error = Workspace::open(Home::isolated_in(home.path()))
        .err()
        .unwrap();
    assert_eq!(error.code, "bad_file");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");
    for (text, code) in [
        (
            r#"{"schema_version":1,"content":{"repos":[],"surprise":1}}"#,
            "bad_file",
        ),
        (
            r#"{"schema_version":99,"content":"anything"}"#,
            "newer_file",
        ),
    ] {
        std::fs::write(&file, text).unwrap();
        let error = Workspace::open(Home::isolated_in(home.path()))
            .err()
            .unwrap();
        assert_eq!(error.code, code);
    }
}

#[tokio::test]
async fn finds_repositories_but_not_inside_them() {
    let root = tempfile::tempdir().unwrap();
    for folder in [
        "a/.git",
        "a/vendored/.git",
        "group/b/.git",
        "node_modules/c/.git",
        ".hidden/d/.git",
    ] {
        std::fs::create_dir_all(root.path().join(folder)).unwrap();
    }
    let found = scan_for_repositories(root.path(), 3);
    assert_eq!(found, [root.path().join("a"), root.path().join("group/b")]);
}

#[test]
fn new_projects_ask_before_code_leaves_the_computer() {
    assert_eq!(AiPolicy::default(), AiPolicy::Ask);
}
