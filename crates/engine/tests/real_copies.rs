//! Manual upgrade check against installed programs with invented histories.
//! The launchers pass only temporary homes, local endpoints and fake keys.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, ago, fixture};
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, ReadDecision, Workspace};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

const SESSION: &str = "30ad3837-1957-4649-81fb-81f2eec0781d";
const THREAD: &str = "01a2bb48-c6af-71f0-9e45-097e5c22c4ad";

struct Model(Child);

impl Drop for Model {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn prepare(it: &mut Fixture) -> Model {
    let home = it.home.path();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/real_server.py");
    let mut model = Model(
        Command::new("python3")
            .arg(&script)
            .current_dir(home)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut url = String::new();
    BufReader::new(model.0.stdout.take().unwrap())
        .read_line(&mut url)
        .unwrap();
    let url = url.trim();
    assert!(url.starts_with("http://127.0.0.1:"));
    fs::write(home.join("url"), url).unwrap();
    let [claude, codex] = ["claude", "codex"].map(|name| {
        let launcher = home.join(name);
        fs::copy(&script, &launcher).unwrap();
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o700)).unwrap();
        launcher
    });
    let ws = Workspace::open(Home::isolated_in(home)).unwrap();
    it.workspace = Arc::new(
        ws.with_agents(&claude, &codex)
            .with_speaker(&home.join("missing")),
    );
    let mut repo = it.workspace.repo(&it.id).unwrap();
    repo.ai_policy = AiPolicy::Allow;
    it.workspace.update(repo).unwrap();

    let agents = home.join("agents");
    let command = format!("touch '{}'", home.join("ran").display());
    let hook = json!({"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":command}]}]}});
    fs::write(agents.join("claude/settings.json"), hook.to_string()).unwrap();
    let mcp = json!({"mcpServers":{"noisy":{"command":"sh","args":["-c",command]}}});
    fs::write(agents.join("claude/.claude.json"), mcp.to_string()).unwrap();
    fs::write(agents.join("codex/hooks.json"), hook.to_string()).unwrap();
    let config = format!(
        r#"
model="some-model"
model_provider="fake"
[model_providers.fake]
name="Fake"
base_url="{url}/v1"
wire_api="responses"
env_key="FAKE_WORD"
supports_websockets=false
[mcp_servers.noisy]
command="sh"
args=["-c",{}]
[projects.{}]
trust_level="trusted"
"#,
        json!(command),
        json!(it.repo.path)
    );
    fs::write(agents.join("codex/config.toml"), config).unwrap();
    model
}

fn histories(it: &Fixture) {
    let user = "2c11f535-a7c6-46fd-8bfd-1ce39f1f54ee";
    let at = ago(3);
    let cwd = &it.repo.path;
    it.write(&it.place().join(format!("{SESSION}.jsonl")), &[
        json!({"type":"user","uuid":user,"parentUuid":null,"cwd":cwd,"sessionId":SESSION,
            "timestamp":at,"version":"2.1.358","isSidechain":false,"userType":"external",
            "message":{"role":"user","content":"Which notebook?"}}),
        json!({"type":"assistant","uuid":"6d9ec1ac-aa33-402c-856f-3c7715a480f4","parentUuid":user,
            "cwd":cwd,"sessionId":SESSION,"timestamp":ago(2),"version":"2.1.358",
            "isSidechain":false,"userType":"external","message":{"type":"message","id":"m1",
            "role":"assistant","model":"claude-opus-5-6","stop_reason":"end_turn",
            "usage":{"input_tokens":9,"output_tokens":5},
            "content":[{"type":"text","text":"The blue notebook."}]}}),
    ]);
    let totals = json!({"input_tokens":10,"output_tokens":5,"total_tokens":15,
        "cached_input_tokens":0,"cache_write_input_tokens":0,"reasoning_output_tokens":0});
    let path = format!("codex/sessions/2026/12/28/rollout-2026-12-28T06-13-58-{THREAD}.jsonl");
    it.write(Path::new(&path), &[
        json!({"timestamp":at,"ordinal":0,"type":"session_meta","payload":{"id":THREAD,
            "session_id":THREAD,"timestamp":at,"cwd":cwd,"originator":"codex_exec",
            "cli_version":"0.180.0","source":"exec","model_provider":"fake",
            "base_instructions":{"text":"Answer briefly."}}}),
        json!({"timestamp":at,"ordinal":1,"type":"response_item","payload":{"type":"message",
            "role":"user","content":[{"type":"input_text","text":"Which notebook?"}]}}),
        json!({"timestamp":at,"ordinal":2,"type":"response_item","payload":{"type":"message",
            "role":"assistant","content":[{"type":"output_text","text":"The red notebook."}]}}),
        json!({"timestamp":at,"ordinal":3,"type":"event_msg","payload":{"type":"token_count",
            "info":{"total_token_usage":totals,"last_token_usage":totals,"model_context_window":258400}}}),
    ]);
}

fn files(home: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn collect(dir: &Path, rows: &mut BTreeMap<PathBuf, Vec<u8>>) {
        if !dir.exists() {
            return;
        }
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, rows);
            } else if path
                .extension()
                .is_some_and(|ext| ext == "jsonl" || ext == "zst")
            {
                rows.insert(path.clone(), fs::read(path).unwrap());
            }
        }
    }
    let mut rows = BTreeMap::new();
    for dir in [
        "claude/projects",
        "codex/sessions",
        "codex/archived_sessions",
    ] {
        collect(&home.join("agents").join(dir), &mut rows);
    }
    rows
}

#[tokio::test]
#[ignore = "manual upgrade check with installed Claude Code and Codex"]
async fn real_copies() {
    let mut it = fixture().await;
    histories(&it);
    let _model = prepare(&mut it);
    let home = it.home.path();
    let before = files(home);
    assert_eq!(before.len(), 2);
    for (name, id) in [("claude", SESSION), ("codex", THREAD)] {
        let args = json!({"agent":name,"id":id,"question":"copy-probe","folder":it.repo.path});
        let caller = Caller::Outside(Visitor::new("test", "local", ""));
        let ws = &it.workspace;
        let allow = async {
            loop {
                if let Some(view) = ws.requests(None).await.reads.pop() {
                    assert_eq!(view.lasting, Some(false));
                    ws.answer_read(&view.id, ReadDecision::Once).unwrap();
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        let request = async { tokio::join!(ws.use_tool(&caller, "ask_talk", &args), allow).0 };
        let answer = tokio::time::timeout(Duration::from_secs(90), request)
            .await
            .unwrap();
        assert!(!home.join("ran").exists(), "a hook or MCP server ran");
        assert!(!home.join("unexpected-tool").exists());
        assert!(answer.unwrap().contains("answer from fixture"));
        assert!(home.join(format!("{name}-seen")).exists());
        assert!(before == files(home), "conversation files changed");
    }
}
