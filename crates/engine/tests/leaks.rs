//! Secrets in what is already committed: found once, told once a day, and in
//! the list until the user says what became of them.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use common::hub::{FakeHub, answer, open};
use owo_git_domain::leaks::{Answer, Reach};
use owo_git_domain::model::{Language, Settings};
use owo_git_domain::secrets::Kind;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{LeakView, Leaked, LeaksView, Workspace};
use serde_json::json;

/// Put together here, so that no other scanner stops at this file.
fn token(end: &str) -> String {
    format!("ghp_{}{end}", "q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1a")
}

struct Setup {
    repo: TestRepo,
    workspace: Workspace,
    id: String,
    folder: PathBuf,
}

async fn setup(repo: TestRepo) -> Setup {
    let folder = repo.path.with_file_name("owo-home");
    let workspace = Workspace::open(Home::isolated_in(&folder)).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    Setup {
        repo,
        workspace,
        id,
        folder,
    }
}

impl Setup {
    async fn look(&self) -> LeaksView {
        self.workspace.look_at_history(&self.id, false).await;
        let view = self.workspace.leaks(&self.id).await.unwrap();
        assert_eq!((view.failure.as_deref(), &view.progress), (None, &None));
        view
    }

    fn leaked(&self) -> Leaked {
        self.workspace.leaked(&self.id).unwrap()
    }

    fn commit(&self, file: &str, text: &str, subject: &str) {
        self.repo.write(file, text);
        self.repo.commit(subject);
    }

    async fn answer(&self, leak: &LeakView, answer: Answer) {
        let done = self.workspace.answer_leak(&self.id, &leak.id, answer);
        done.await.unwrap();
    }
}

fn paths(leak: &LeakView) -> Vec<&str> {
    leak.places
        .iter()
        .map(|place| place.path.as_str())
        .collect()
}

#[tokio::test]
async fn a_deleted_key_is_still_in_the_history() {
    let at = setup(TestRepo::new()).await;
    at.commit("a.py", &format!("KEY = '{}'\n", token("Qe")), "feat: key");
    at.commit("b/c.py", &format!("X = '{}'\n", token("Qe")), "feat: again");
    std::fs::remove_file(at.repo.path.join("a.py")).unwrap();
    std::fs::remove_file(at.repo.path.join("b/c.py")).unwrap();
    at.repo.commit("fix: no key");
    let view = at.look().await;
    assert!(view.looked_at.is_some() && !view.shallow);
    let [leak] = &view.leaks[..] else {
        panic!("{:?}", view.leaks);
    };
    assert_eq!(paths(leak), ["b/c.py", "a.py"], "one secret, two places");
    assert_eq!(leak.places[0].line, Some(1));
    assert!(leak.places[0].date.as_deref().unwrap().starts_with("20"));
    assert_eq!(
        (leak.kind, leak.service.as_deref()),
        (Kind::Key, Some("GitHub"))
    );
    assert_eq!((leak.hint.as_str(), leak.certain), ("ghp_…", true));
    assert_eq!((leak.reach, leak.still_there), (Reach::Local, Some(false)));
    assert_eq!(leak.page, Some("https://github.com/settings/tokens"));
    // Only here, so there is time until the next push.
    assert_eq!(at.leaked(), Leaked::default());

    // Neither the answer nor the file has the key in it.
    let file = at.folder.join(format!("leaks/{}.json", at.id));
    let kept = std::fs::read_to_string(&file).unwrap();
    let shown = serde_json::to_string(&view).unwrap();
    assert!(!kept.contains(&token("Qe")[4..]) && !shown.contains(&token("Qe")[4..]));
    // Looking once more changes nothing, and writes nothing.
    let written = std::fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(at.look().await.leaks, view.leaks);
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        written
    );

    at.commit("d.py", &format!("X = '{}'\n", token("Qe")), "feat: back");
    let view = at.look().await;
    assert_eq!(paths(&view.leaks[0]), ["b/c.py", "a.py", "d.py"]);
    assert_eq!(view.leaks[0].still_there, Some(true));
}

#[tokio::test]
async fn merges_stashes_and_tags_are_part_of_it() {
    let at = setup(TestRepo::diverged()).await;
    // Neither side had this line, only the merge.
    assert!(!at.repo.try_git(&["merge", "-q", "main"]).0, "a conflict");
    at.repo.write("file.txt", "a\nBOTH\nc\n");
    at.commit("m.py", &format!("KEY = '{}'\n", token("m1")), "merge");
    assert_eq!(
        at.repo
            .git(&["log", "-1", "--format=%P"])
            .split(' ')
            .count(),
        2
    );
    at.repo
        .write("file.txt", &format!("KEY = '{}'\n", token("s1")));
    at.repo
        .write("new.py", &format!("KEY = '{}'\n", token("s2")));
    at.repo.git(&["stash", "-q", "--include-untracked"]);
    at.repo.git(&["switch", "-q", "--detach"]);
    at.commit("t.py", &format!("KEY = '{}'\n", token("t1")), "tagged");
    at.repo.git(&["tag", "-a", "v1", "-m", "v1"]);
    at.repo.git(&["switch", "-q", "main"]);
    let view = at.look().await;
    let mut found: Vec<&str> = view.leaks.iter().flat_map(paths).collect();
    found.sort_unstable();
    assert_eq!(found, ["file.txt", "m.py", "new.py", "t.py"]);
}

#[tokio::test]
async fn once_pushed_it_is_urgent_until_it_is_replaced() {
    let at = setup(TestRepo::new()).await;
    at.repo.with_remote();
    at.commit("a.py", &format!("KEY = '{}'\n", token("Qe")), "feat: key");
    assert_eq!(at.look().await.leaks[0].reach, Reach::Local);
    at.repo.git(&["push", "-q"]);
    let view = at.look().await;
    // A folder is nobody else's, but every clone has it.
    assert_eq!(view.leaks[0].reach, Reach::Private);
    let urgent = Leaked {
        urgent: 1,
        pressing: 1,
        due: true,
    };
    assert_eq!(at.leaked(), urgent);

    // It says which project and what it is, and nothing about the place.
    let alarms = at.workspace.take_alarms(Language::Chinese).unwrap();
    assert_eq!(alarms.len(), 1);
    assert_eq!(alarms[0].title, "repo：1 个密钥需要更换");
    assert!(alarms[0].text.starts_with("GitHub。"));
    assert!(!alarms[0].text.contains("a.py"));
    assert!(!at.leaked().due, "not again before tomorrow");
    assert_eq!(at.workspace.take_alarms(Language::Chinese).unwrap(), []);

    // Not today. The mark stays.
    at.answer(&view.leaks[0], Answer::Later).await;
    assert_eq!((at.leaked().urgent, at.leaked().pressing), (1, 0));
    at.answer(&view.leaks[0], Answer::Replaced).await;
    assert_eq!(at.leaked(), Leaked::default());
    assert_eq!(at.look().await.leaks[0].answer, Answer::Replaced);

    // The new key in the same place is another secret.
    at.commit("a.py", &format!("KEY = '{}'\n", token("Zz")), "feat: key");
    at.repo.git(&["push", "-q"]);
    let view = at.look().await;
    assert_eq!(at.leaked(), urgent);
    let answers: Vec<Answer> = view.leaks.iter().map(|leak| leak.answer).collect();
    assert_eq!(answers, [Answer::Open, Answer::Replaced]);

    let gone = at.workspace.answer_leak(&at.id, "x", Answer::Later).await;
    assert_eq!(gone.unwrap_err().code, "leak_not_found");
}

#[tokio::test]
async fn what_is_not_a_secret_is_known_to_commits_too() {
    let at = setup(TestRepo::new()).await;
    at.repo.with_remote();
    at.commit("a.py", &format!("KEY = '{}'\n", token("Qe")), "feat: key");
    at.repo.git(&["push", "-q"]);
    let leak = at.look().await.leaks.remove(0);
    at.answer(&leak, Answer::NotSecret).await;
    assert_eq!(at.leaked(), Leaked::default());
    assert_eq!(at.workspace.not_secret(&at.id).unwrap().len(), 1);
    // Taken back in the settings of the project, it counts again.
    let marks = at.workspace.not_secret(&at.id).unwrap();
    let marks = [marks[0].id.clone()];
    at.workspace
        .mark_secret_again(&at.id, &marks)
        .await
        .unwrap();
    assert_eq!(at.leaked().urgent, 1);
    at.answer(&leak, Answer::NotSecret).await;
    at.answer(&leak, Answer::Open).await;
    assert_eq!(at.leaked().urgent, 1);
}

#[tokio::test]
async fn a_tag_without_a_branch_on_the_remote_counts() {
    let at = setup(TestRepo::new()).await;
    at.repo.with_remote();
    at.repo.git(&["switch", "-q", "-c", "release"]);
    at.commit("a.py", &format!("KEY = '{}'\n", token("Qe")), "release");
    at.repo.git(&["tag", "-a", "v1", "-m", "v1"]);
    at.repo.git(&["push", "-q", "origin", "v1"]);
    assert_eq!(at.look().await.leaks[0].reach, Reach::Private);
}

#[tokio::test]
async fn what_is_left_out_is_said_and_made_up_for() {
    let whole = TestRepo::new();
    whole.write("a.py", &format!("KEY = '{}'\n", token("Qe")));
    whole.commit("feat: key");
    std::fs::remove_file(whole.path.join("a.py")).unwrap();
    whole.commit("fix: no key");
    let at = setup(TestRepo::new()).await;
    let address = format!("file://{}", whole.path.display());
    let part = at.repo.path.with_file_name("part");
    let part = part.to_str().unwrap();
    at.repo.git(&["clone", "-q", "--depth=1", &address, part]);
    let id = at.workspace.add(part.as_ref()).await.unwrap().id;
    at.workspace.look_at_history(&id, false).await;
    let view = at.workspace.leaks(&id).await.unwrap();
    assert!(view.shallow && view.leaks.is_empty());
    at.repo.git(&["-C", part, "fetch", "-q", "--unshallow"]);
    at.workspace.look_at_history(&id, false).await;
    let view = at.workspace.leaks(&id).await.unwrap();
    assert!(!view.shallow);
    assert_eq!(view.leaks.len(), 1);
}

#[tokio::test]
async fn a_history_that_cannot_be_read_is_not_a_clean_one() {
    let at = setup(TestRepo::new()).await;
    at.commit("a.py", "x = 1\n", "feat: a");
    let blob = at.repo.git(&["rev-parse", "HEAD:a.py"]);
    let object = format!(".git/objects/{}/{}", &blob[..2], &blob[2..]);
    std::fs::remove_file(at.repo.path.join(object)).unwrap();
    at.workspace.look_at_history(&at.id, false).await;
    let view = at.workspace.leaks(&at.id).await.unwrap();
    assert!(view.failure.is_some() && view.progress.is_some());
    // Once it is whole again, it goes on when the user asks.
    at.repo.git(&["hash-object", "-w", "a.py"]);
    at.workspace.look_at_history(&at.id, false).await;
    assert!(at.workspace.leaks(&at.id).await.unwrap().failure.is_some());
    at.workspace.look_at_history(&at.id, true).await;
    let view = at.workspace.leaks(&at.id).await.unwrap();
    assert_eq!((view.failure, view.progress), (None, None));
}

#[tokio::test]
async fn it_can_be_turned_off_but_not_for_a_click() {
    let at = setup(TestRepo::new()).await;
    at.commit("a.py", &format!("KEY = '{}'\n", token("Qe")), "feat: key");
    let off = Settings {
        check_history: false,
        ..at.workspace.settings()
    };
    at.workspace.save_settings(off).unwrap();
    assert!(at.look().await.leaks.is_empty());
    at.workspace.look_at_history(&at.id, true).await;
    assert_eq!(at.workspace.leaks(&at.id).await.unwrap().leaks.len(), 1);
}

#[tokio::test]
async fn github_says_who_can_read_it() {
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        "POST /graphql" => answer(
            200,
            json!({ "data": { "viewer": { "login": "ann" }, "r0": {
                "name": "demo", "isPrivate": false, "parent": null,
                "owner": { "__typename": "User", "login": "ann" } } } }),
        ),
        _ => answer(
            200,
            json!({ "private": false, "security_and_analysis": {
                "secret_scanning": { "status": "enabled" },
                "secret_scanning_push_protection": { "status": "disabled" } } }),
        ),
    })
    .await;
    let repo = TestRepo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
    repo.write("a.py", &format!("KEY = '{}'\n", token("Qe")));
    repo.commit("feat: key");
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let (_folder, workspace, id) = open(&hub, &repo).await;
    workspace.look_at_history(&id, false).await;
    let view = workspace.leaks(&id).await.unwrap();
    assert_eq!(view.leaks[0].reach, Reach::Public);
    // Nothing is asked about it a second time before tomorrow.
    let asked = hub.asked("POST /graphql").len();
    workspace.look_at_history(&id, false).await;
    assert_eq!(hub.asked("POST /graphql").len(), asked);

    let protection = workspace.protection(&id).await.unwrap().unwrap();
    assert!(!protection.private);
    let on = (protection.scanning, protection.push_protection);
    assert_eq!(on, (Some(true), Some(false)));
    let page = "https://github.com/ann/demo/settings/security_analysis";
    assert_eq!(protection.settings, page);
}

/// Without a window, the service tells it itself, and only once.
#[cfg(unix)]
#[tokio::test]
async fn the_system_tells_it_if_no_window_does() {
    use std::os::unix::fs::PermissionsExt;
    let at = setup(TestRepo::new()).await;
    at.repo.with_remote();
    at.commit("a.py", &format!("KEY = '{}'\n", token("Qe")), "feat: key");
    at.repo.git(&["push", "-q"]);
    let program = at.folder.join("speaker");
    std::fs::write(&program, "#!/bin/sh\necho \"$1|$2\" >> \"$0.log\"\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let workspace = at.workspace.with_speaker(&program);
    workspace.look_at_history(&at.id, false).await;
    workspace.speak_up().await;
    workspace.speak_up().await;
    let said = std::fs::read_to_string(at.folder.join("speaker.log")).unwrap();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.starts_with("repo") && said.contains("|GitHub"));
}

/// Otherwise it goes on writing while the program waits for its last answers.
#[tokio::test]
async fn it_stops_as_soon_as_the_program_ends() {
    let at = setup(TestRepo::new()).await;
    let workspace = Arc::new(at.workspace);
    let looking = tokio::spawn(Arc::clone(&workspace).look_back_regularly());
    workspace.stop_looking_back();
    let ended = tokio::time::timeout(Duration::from_secs(5), looking).await;
    assert!(ended.is_ok_and(|ended| ended.is_ok()));
}
