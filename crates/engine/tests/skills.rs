//! Skills in a temporary home folder, and a small registry on this computer.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use owo_git_domain::skill::Trigger;
use owo_git_engine::skills::{Skill, SkillChange, SkillList, SkillPlace};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct World {
    folder: TempDir,
    repo: TestRepo,
    workspace: Workspace,
    project: String,
}

impl World {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let repo = TestRepo::new();
        let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
        let project = workspace.add(&repo.path).await.unwrap().id;
        World {
            folder,
            repo,
            workspace,
            project,
        }
    }

    fn user(&self, path: &str) -> PathBuf {
        self.folder.path().join("user").join(path)
    }

    fn write(&self, path: &str, text: &str) {
        write(&self.user(path), text);
    }

    async fn list(&self) -> SkillList {
        self.workspace.skills(Some(&self.project)).await.unwrap()
    }

    async fn turn(&self, agent: &str, skill: &str, here: bool, on: bool) -> SkillList {
        let project = here.then_some(self.project.as_str());
        let change = SkillChange {
            agent: agent.to_owned(),
            skill: skill.to_owned(),
            enabled: on,
        };
        self.workspace.change_skill(project, change).await.unwrap();
        self.list().await
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn skill<'a>(list: &'a SkillList, agent: &str, name: &str) -> &'a Skill {
    let mut skills = list.skills.iter();
    skills
        .find(|skill| skill.agent == agent && skill.folder == name)
        .unwrap()
}

const DEMO: &str =
    "---\nname: demo\ndescription: Does it.\nmetadata:\n  author: Ann\n---\n# Steps\n";

#[tokio::test]
async fn finds_skills_of_all_agents_and_says_what_they_are() {
    let world = World::new().await;
    world.write(".claude/skills/demo/SKILL.md", DEMO);
    world.write(".claude/skills/demo/scripts/run.sh", "echo");
    world.write(".claude/skills/broken/README.md", "");
    world.write(".codex/skills/.system/built-in/SKILL.md", DEMO);
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        world.user(".claude/skills/demo"),
        world.user(".codex/skills/demo"),
    )
    .unwrap();
    world.repo.write(
        ".claude/skills/local/SKILL.md",
        "---\ndisable-model-invocation: true\n---\n",
    );
    world.repo.write(
        "skills-lock.json",
        r#"{"version":2,"skills":{"local":{"source":"ann/skills"}}}"#,
    );
    let list = world.list().await;
    let demo = skill(&list, "claude", "demo");
    assert_eq!(demo.info.author.as_deref(), Some("Ann"));
    assert!(demo.state.enabled && demo.state.user_switch && demo.state.project_switch);
    let local = skill(&list, "claude", "local");
    assert_eq!(
        (local.place, local.info.trigger),
        (SkillPlace::Project, Trigger::User)
    );
    assert_eq!(local.source.as_deref(), Some("ann/skills"));
    assert_eq!(skill(&list, "codex", "built-in").place, SkillPlace::System);
    #[cfg(unix)]
    assert_eq!(skill(&list, "codex", "demo").origin, demo.origin);
    assert_eq!(list.problems.len(), 1);
    assert!(list.problems[0].path.ends_with("broken"));
    let used: Vec<_> = list
        .agents
        .iter()
        .filter(|a| a.installed)
        .map(|a| a.id)
        .collect();
    assert_eq!(used, ["claude", "codex"]);

    let text = world.workspace.skill_text(None, &demo.id).await.unwrap();
    assert_eq!(text.text, "# Steps\n");
    assert_eq!(text.files, ["SKILL.md", "scripts/run.sh"]);
    let error = world
        .workspace
        .skill_text(None, &local.id)
        .await
        .unwrap_err();
    assert_eq!(error.code, "unknown_skill", "belongs to a project");
}

#[tokio::test]
async fn claude_settings_keep_everything_else() {
    let world = World::new().await;
    world.write(".claude/skills/demo/SKILL.md", DEMO);
    let before = "{\n  \"zebra\": 1,\n  \"apple\": {\n    \"b\": 2,\n    \"a\": 1\n  }\n}\n";
    world.write(".claude/settings.json", before);
    let read = || std::fs::read_to_string(world.user(".claude/settings.json")).unwrap();

    // Off here only.
    let list = world.turn("claude", "demo", true, false).await;
    let state = &skill(&list, "claude", "demo").state;
    assert!(!state.enabled && state.decided_by == Some(SkillPlace::Project));
    assert_eq!(read(), before);
    let own: Value = serde_json::from_str(&world.repo.read(".claude/settings.local.json")).unwrap();
    assert_eq!(own, json!({ "skillOverrides": { "demo": "off" } }));
    assert!(
        world.workspace.skills(None).await.unwrap().skills[0]
            .state
            .enabled
    );

    // Off everywhere, but on here.
    world.turn("claude", "demo", false, false).await;
    assert!(read().starts_with("{\n  \"zebra\": 1,\n  \"apple\": {\n    \"b\": 2,"));
    let list = world.turn("claude", "demo", true, true).await;
    assert!(skill(&list, "claude", "demo").state.enabled);
    assert!(
        !world.workspace.skills(None).await.unwrap().skills[0]
            .state
            .enabled
    );
    world.turn("claude", "demo", false, true).await;
    assert_eq!(read(), before, "exactly as before");
}

#[tokio::test]
async fn damaged_settings_are_reported_and_not_touched() {
    let world = World::new().await;
    world.write(".claude/skills/demo/SKILL.md", DEMO);
    world.write(".claude/settings.json", "{ // mine\n}");
    let list = world.list().await;
    assert_eq!(list.problems[0].error, "skill_settings_unreadable");
    let state = &skill(&list, "claude", "demo").state;
    assert!(!state.user_switch && !state.project_switch);
    let change = SkillChange {
        agent: "claude".to_owned(),
        skill: "demo".to_owned(),
        enabled: false,
    };
    let error = world
        .workspace
        .change_skill(None, change)
        .await
        .unwrap_err();
    assert_eq!(error.code, "skill_settings_unreadable");
    let text = std::fs::read_to_string(world.user(".claude/settings.json")).unwrap();
    assert_eq!(text, "{ // mine\n}");
}

#[tokio::test]
async fn codex_and_others_use_their_own_formats() {
    let world = World::new().await;
    for agent in [".codex", ".copilot", ".gemini", ".grok", ".cursor"] {
        world.write(&format!("{agent}/skills/demo/SKILL.md"), DEMO);
    }
    world.write(".gemini/settings.json", "{}");
    let config = "# my settings\nmodel = \"x\" # fast\n\n[tools]\na = 1\n";
    world.write(".codex/config.toml", config);
    let read = |path: &str| std::fs::read_to_string(world.user(path)).unwrap();

    let list = world.turn("codex", "demo", false, false).await;
    let state = &skill(&list, "codex", "demo").state;
    assert!(!state.enabled && state.user_switch && !state.project_switch);
    let text = read(".codex/config.toml");
    assert!(text.starts_with(config) && text.contains("[[skills.config]]\nname = \"demo\""));
    let list = world.turn("codex", "demo", false, true).await;
    assert!(skill(&list, "codex", "demo").state.enabled);
    assert!(!read(".codex/config.toml").contains("demo"));

    let list = world.turn("gemini", "demo", true, false).await;
    assert!(!skill(&list, "gemini", "demo").state.enabled);
    let own: Value = serde_json::from_str(&world.repo.read(".gemini/settings.json")).unwrap();
    assert_eq!(own, json!({ "skills": { "disabled": ["demo"] } }));
    let list = world.turn("copilot", "demo", false, false).await;
    let state = &skill(&list, "copilot", "demo").state;
    assert!(!state.project_switch, "a project cannot turn it on again");
    world.turn("grok", "demo", false, false).await;
    assert!(read(".grok/config.toml").contains("disabled = [\"demo\"]"));

    for (agent, here) in [("cursor", false), ("codex", true), ("grok", true)] {
        let change = SkillChange {
            agent: agent.to_owned(),
            skill: "demo".to_owned(),
            enabled: false,
        };
        let project = here.then_some(world.project.as_str());
        let error = world.workspace.change_skill(project, change).await;
        assert_eq!(error.unwrap_err().code, "skill_no_switch", "{agent}");
    }
}

#[tokio::test]
async fn antigravity_is_told_apart_from_gemini_cli() {
    let installed = |list: &SkillList| -> Vec<&str> {
        list.agents
            .iter()
            .filter(|a| a.installed)
            .map(|a| a.id)
            .collect()
    };
    let bare = World::new().await;
    bare.write(".gemini/skills/demo/SKILL.md", DEMO);
    assert_eq!(installed(&bare.list().await), ["gemini"]);

    let only_gemini = World::new().await;
    only_gemini.write(".gemini/settings.json", "{}");
    only_gemini.write(".gemini/skills/demo/SKILL.md", DEMO);
    assert_eq!(installed(&only_gemini.list().await), ["gemini"]);

    let world = World::new().await;
    world.write(".gemini/config/skills/demo/SKILL.md", DEMO);
    assert_eq!(installed(&world.list().await), ["antigravity"]);

    let before = "{\n  \"entries\": [{ \"path\": \"extra\" }]\n}\n";
    world.write(".gemini/config/skills.json", before);
    let list = world.turn("antigravity", "demo", true, false).await;
    let state = &skill(&list, "antigravity", "demo").state;
    assert!(!state.enabled && state.decided_by == Some(SkillPlace::Project));
    let own: Value = serde_json::from_str(&world.repo.read(".agents/skills.json")).unwrap();
    assert_eq!(own, json!({ "exclude": ["demo"] }));
    let read = || std::fs::read_to_string(world.user(".gemini/config/skills.json")).unwrap();
    assert_eq!(read(), before);

    world.turn("antigravity", "demo", true, true).await;
    let list = world.turn("antigravity", "demo", false, false).await;
    let state = &skill(&list, "antigravity", "demo").state;
    assert!(!state.enabled && !state.project_switch);
    world.turn("antigravity", "demo", false, true).await;
    assert_eq!(read(), before);

    world.write(".gemini/settings.json", "{}");
    assert_eq!(installed(&world.list().await), ["gemini", "antigravity"]);

    let cli = World::new().await;
    cli.write(".gemini/antigravity-cli/state", "");
    assert_eq!(installed(&cli.list().await), ["antigravity"]);
    let app = World::new().await;
    app.write(".gemini/antigravity/state", "");
    assert_eq!(installed(&app.list().await), ["antigravity"]);
}

/// Answers searches and downloads. `path` is the name of the extra file.
async fn registry(path: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buffer = [0; 8192];
            let count = socket.read(&mut buffer).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..count]).into_owned();
            let (status, body) = if request.starts_with("GET /api/search?q=a+%26+b&") {
                let skill = json!({ "id": "ann/skills/demo", "name": "demo", "installs": 7 });
                (200, json!({ "skills": [skill, { "id": "../x" }] }))
            } else if request.starts_with("GET /api/download/ann/skills/demo ") {
                let files = json!([
                    { "path": "SKILL.md", "contents": DEMO },
                    { "path": path, "contents": "echo" },
                ]);
                (200, json!({ "files": files, "hash": "h1" }))
            } else if request.starts_with("GET /api/v1/skills/audit/ann/skills/demo ") {
                let audit = json!({ "provider": "S", "status": "fail", "riskLevel": "HIGH" });
                (200, json!({ "audits": [audit] }))
            } else {
                (404, json!({}))
            };
            let text = body.to_string();
            let head = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                text.len()
            );
            let _ = socket.write_all(format!("{head}{text}").as_bytes()).await;
        }
    });
    url
}

#[tokio::test]
async fn installs_what_the_user_has_read_and_overwrites_nothing() {
    let mut world = World::new().await;
    world.workspace = world
        .workspace
        .with_market(&registry("scripts/run.sh").await);
    world.write(".claude/x", "");
    let workspace = &world.workspace;
    assert!(workspace.search_skills("a").await.unwrap().is_empty());
    let found = workspace.search_skills("a & b").await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].author.as_str(), found[0].installs), ("ann", 7));

    let detail = workspace.market_skill("ann/skills/demo").await.unwrap();
    assert_eq!(detail.files, ["SKILL.md", "scripts/run.sh"]);
    assert!(!detail.audits[0].passed && detail.audits[0].risk.as_deref() == Some("high"));
    let agents = || vec!["claude".to_owned(), "copilot".to_owned()];
    let id = "ann/skills/demo";
    let error = workspace.install_skill(None, id, "old", agents()).await;
    assert_eq!(error.unwrap_err().code, "skill_changed");
    let list = workspace
        .install_skill(None, id, "h1", agents())
        .await
        .unwrap();
    let demo = skill(&list, "claude", "demo");
    assert_eq!(demo.source.as_deref(), Some("ann/skills"));
    assert!(world.user(".copilot/skills/demo/scripts/run.sh").is_file());
    let error = workspace.install_skill(None, id, "h1", agents()).await;
    assert_eq!(error.unwrap_err().code, "skill_exists");
    let error = workspace.market_skill("ann/skills/none").await;
    assert_eq!(error.unwrap_err().code, "unknown_skill");
}

#[tokio::test]
async fn refuses_files_that_leave_the_folder() {
    let mut world = World::new().await;
    world.workspace = world
        .workspace
        .with_market(&registry("../../evil.sh").await);
    let error = world.workspace.market_skill("ann/skills/demo").await;
    assert_eq!(error.unwrap_err().code, "market_bad_answer");
}
