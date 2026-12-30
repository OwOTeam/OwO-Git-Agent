//! What the user has set, the list of projects, and what agents may do there.

use std::collections::BTreeMap;

use owo_git_domain::model::{RepoEntry, Settings, Theme};
use owo_git_engine::store::new_entry;
use owo_git_engine::workspace::{SharingLevel, VisitsChange};
use serde_json::{Value, json};

use super::{Disk, knows_the_same, seen, with, without};
use crate::common::TestRepo;
use crate::version_1_0_0::settings as old;

fn models() -> Value {
    json!({ "claude": { "model": "opus", "effort": "high" },
        "codex": { "model": "gpt-5.5", "effort": "low" } })
}

fn settings() -> Value {
    json!({ "interface": "classic", "theme": "light", "motion": "off", "language": "de",
        "commit_language": "zh-CN", "fetch_minutes": 5, "default_provider": "ollama",
        "default_agent": "codex", "agent_models": models(),
        "rehearse": { "on": true, "without": ["stage", "push"] }, "confirm_changes": false,
        "guide_done": true, "read_claude": true, "read_codex": false, "keep_in_tray": true,
        "notify_commits": false, "notify_ci": false, "notify_done": false, "notify_leaks": false,
        "check_history": false, "updates": "never", "offer_skill_pack": false,
        "online_pictures": true })
}

fn project(repo: &TestRepo) -> Value {
    let entry = new_entry(&repo.path);
    json!({ "id": entry.id, "path": entry.path, "name": "Shop", "group": "Mine", "pinned": true,
        "ai_policy": "allow", "agent_policy": "allow",
        "logo": { "kind": "file", "path": "logo.svg" }, "wiki": "../wiki",
        "chat_model": { "provider": "ollama", "model": "gemma4" },
        "check": { "command": "make test", "rounds": 2 }, "agent_models": models(),
        "skill_pack": true })
}

/// Two projects on the list, and their ids.
fn projects(disk: &Disk) -> ([TestRepo; 2], [String; 2]) {
    let repos = [TestRepo::new(), TestRepo::new()];
    let entries = repos.each_ref().map(project);
    let ids = entries
        .each_ref()
        .map(|entry| entry["id"].as_str().unwrap().to_owned());
    let first = entries.map(|entry| without(&entry, &["agent_models"]));
    disk.put("projects.json", &json!({ "repos": first }));
    (repos, ids)
}

#[tokio::test]
async fn the_settings() {
    knows_the_same::<Settings, old::Settings>(&settings());
    let disk = Disk::new();
    let more = json!({ "agent_models": models() });
    disk.knows_the_same::<old::MoreSettings>("settings.more.json", &more, || disk.starts());
    let shell = json!({ "shell": 7 });
    disk.knows_the_same::<old::TerminalSettings>("settings.terminal.json", &shell, || {
        disk.open().terminal_shells().map(drop)
    });
    let first = without(&settings(), &["agent_models"]);
    disk.put("settings.json", &first);

    let workspace = disk.open();
    let mut all = workspace.settings();
    all.theme = Theme::Dark;
    all.agent_models.codex.as_mut().unwrap().effort = Some("high".to_owned());
    workspace.save_settings(all).unwrap();
    let shell = workspace.terminal_shells().unwrap().available[0].id;
    workspace.save_terminal_shell(Some(shell)).unwrap();

    let expected = with(&first, &[("/theme", json!("dark"))]);
    let expected = seen::<old::Settings>(&expected);
    assert_eq!(disk.read::<old::Settings>("settings.json"), expected);
    let expected = with(&more, &[("/agent_models/codex/effort", json!("high"))]);
    let read = disk.read::<old::MoreSettings>("settings.more.json");
    assert_eq!(read, expected);
    let read = disk.read::<old::TerminalSettings>("settings.terminal.json");
    assert!(read["shell"].is_u64() && read["shell"] != 7);
}

#[tokio::test]
async fn the_list_of_projects() {
    knows_the_same::<RepoEntry, old::RepoEntry>(&project(&TestRepo::new()));
    let disk = Disk::new();
    let (_repos, [id, other]) = projects(&disk);
    let list = disk.read::<old::Projects>("projects.json");
    let more = json!({ &id: { "agent_models": models() } });
    type More = BTreeMap<String, old::MoreOfProject>;
    let second = "projects.more.json";
    disk.knows_the_same::<More>(second, &more, || disk.starts());

    let workspace = disk.open();
    let mut entry = workspace.repo(&id).unwrap();
    entry.name = "Renamed".to_owned();
    entry.agent_models.claude = None;
    workspace.update(entry).unwrap();

    let expected = with(&list, &[("/repos/0/name", json!("Renamed"))]);
    assert_eq!(disk.read::<old::Projects>("projects.json"), expected);
    let claude = format!("/{id}/agent_models/claude");
    let expected = with(&more, &[(&claude, Value::Null)]);
    assert_eq!(disk.read::<More>(second), expected);
    assert_eq!(workspace.repo(&other).unwrap().name, "Shop");
}

#[tokio::test]
async fn who_may_read_conversations() {
    let disk = Disk::new();
    let (_repos, [id, other]) = projects(&disk);
    let sharing = json!({ "all": true, "projects": [&id] });
    disk.knows_the_same::<old::Sharing>("settings.sharing.json", &sharing, || disk.starts());
    let levels = json!({ "all": "ask", "projects": { &id: "read" }, "inherited": [&other] });
    disk.knows_the_same::<old::Levels>("settings.asking.json", &levels, || disk.starts());

    let workspace = disk.open();
    let first = Some(SharingLevel::First);
    workspace.set_sharing(Some(&id), first).unwrap();
    let expected = json!({ "all": "ask", "projects": { &id: "first" }, "inherited": [&other] });
    let read = disk.read::<old::Levels>("settings.asking.json");
    assert_eq!(read, expected);
    let expected = json!({ "all": false, "projects": [&other] });
    let read = disk.read::<old::Sharing>("settings.sharing.json");
    assert_eq!(read, expected);
}

#[tokio::test]
async fn where_agents_are_followed_and_asked() {
    let disk = Disk::new();
    let (_repos, [id, other]) = projects(&disk);
    let consents = json!({ "projects": [&id, "zz"], "hooks": ["/home/ann/hooks.json"] });
    for file in ["followed.json", "held.json"] {
        disk.knows_the_same::<old::Consents>(file, &consents, || disk.starts());
    }
    let visits = json!({ "paused": false, "shown": true,
        "stopped": [{ "project": &other, "name": "codex" }] });
    let file = "outside-agents.json";
    disk.knows_the_same::<old::Visits>(file, &visits, || disk.starts());

    let workspace = disk.open();
    workspace.remove(&id).unwrap();
    let expected = with(&consents, &[("/projects", json!(["zz"]))]);
    for file in ["followed.json", "held.json"] {
        assert_eq!(disk.read::<old::Consents>(file), expected, "{file}");
    }
    let paused = VisitsChange {
        paused: Some(true),
        shown: None,
    };
    workspace.change_visits(paused).unwrap();
    let expected = with(&visits, &[("/paused", json!(true))]);
    assert_eq!(disk.read::<old::Visits>(file), expected);
}

#[tokio::test]
async fn the_star() {
    let disk = Disk::new();
    let star = json!({ "has_star": true, "thanked": true, "put_away": false });
    disk.put("star.json", &star);
    let workspace = disk.open();
    let program = || workspace.keepsake().map(drop);
    disk.knows_the_same::<old::Star>("star.json", &star, program);
    workspace.put_keepsake_away(true).unwrap();
    let expected = with(&star, &[("/put_away", json!(true))]);
    assert_eq!(disk.read::<old::Star>("star.json"), expected);
}
