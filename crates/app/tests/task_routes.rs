//! Exercise the full service, including the loopback HTTP relay and MCP,
//! without starting any installed clients or contacting a real provider.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[path = "real_routes/provider.rs"]
mod provider;
mod service;

use owo_git_domain::usage::Feature;
use owo_git_engine::{
    ledger::{Ledger, now},
    store::Home,
};
use reqwest::Method;
use serde_json::{Value, json};
use service::Service;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

struct Fixture {
    _provider: provider::Provider,
    service: Service,
    home: tempfile::TempDir,
    repo: tempfile::TempDir,
    base: String,
    url: String,
    route: Value,
    agent: &'static str,
}

fn key() -> String {
    format!("{}-{}", "only", "fixture")
}

impl Fixture {
    async fn new(agent: &'static str) -> Self {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let root = home.path();
        let (server, url) = provider::server(root, repo.path());
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in ["claude", "codex"] {
            let client = root.join(name);
            fs::copy(manifest.join("tests/task_routes/agent.py"), &client).unwrap();
            fs::set_permissions(&client, fs::Permissions::from_mode(0o700)).unwrap();
            fs::copy(
                manifest.join("../engine/tests/agents").join(name),
                root.join(format!("{name}-plan")),
            )
            .unwrap();
        }
        let service = Service::start_with(
            root,
            &[
                ("OWO_GIT_AGENT_CLAUDE", &root.join("claude")),
                ("OWO_GIT_AGENT_CODEX", &root.join("codex")),
                ("OWO_GIT_AGENT_ANTIGRAVITY", &root.join("absent")),
                ("OWO_GIT_AGENT_SPEAKER", &root.join("absent")),
                ("CLAUDE_CONFIG_DIR", &root.join("empty")),
                ("CODEX_HOME", &root.join("empty")),
            ],
        );
        let id = service.add_project(repo.path()).await;
        let route = if agent == "claude" {
            json!({"provider":"anthropic","model":"claude-sonnet-4-6"})
        } else {
            json!({"provider":"custom","model":"fixture-model"})
        };
        let f = Self {
            _provider: server,
            service,
            home,
            repo,
            base: format!("/projects/{id}"),
            url,
            route,
            agent,
        };
        f.policy("allow").await;
        f.configure(&f.url, key()).await;
        f
    }

    async fn get(&self, path: &str) -> Value {
        let (status, data) = self.service.read(&self.service.token, path).await;
        assert_eq!(status, 200);
        data
    }

    async fn send(&self, method: Method, path: &str, data: Value, error: &str) -> Value {
        let (status, value) = self
            .service
            .ask(&self.service.token, method, path, &data)
            .await;
        let code = value["code"].as_str().unwrap_or_default();
        if error.is_empty() {
            assert!(matches!(status, 200 | 204), "unexpected {status} {code}");
        } else {
            assert!(
                status >= 400 && code.ends_with(error),
                "unexpected {status} {code}"
            );
        }
        value
    }

    async fn policy(&self, policy: &str) {
        let mut project = self.get("/projects").await["projects"][0].clone();
        project["ai_policy"] = json!(policy);
        project["agent_policy"] = json!("allow");
        self.send(Method::PUT, &self.base, project, "").await;
    }

    async fn configure(&self, url: &str, key: String) {
        let path = format!("/providers/{}", self.route["provider"].as_str().unwrap());
        self.send(
            Method::PUT,
            &path,
            json!({"base_url":url,"model":self.route["model"],"key":key}),
            "",
        )
        .await;
    }

    fn task(&self, text: &str) -> Value {
        // The server must disregard the other agent and its default model.
        let other = if self.agent == "codex" {
            "claude"
        } else {
            "codex"
        };
        json!({"agent":other,"permission":"manual","tree":false,"push":false,"route":self.route,"text":text})
    }

    async fn seen(&self, body: &Value) -> Value {
        let mut query = json!({"permission":body["permission"],"route":body["route"]});
        if body["id"].is_string() {
            query["task"] = body["id"].clone();
        }
        self.send(
            Method::POST,
            &format!("{}/task-models/preview", self.base),
            query,
            "",
        )
        .await["seen_route"]
            .clone()
    }

    async fn begin(&self, mut body: Value) -> String {
        if body["seen_route"].is_null() {
            body["seen_route"] = self.seen(&body).await;
        }
        let path = format!("{}/tasks", self.base);
        let task = self.send(Method::POST, &path, body, "").await;
        assert_eq!(task["agent"], self.agent);
        assert_eq!(task["route"], self.route);
        format!("{path}/{}", task["id"].as_str().unwrap())
    }

    async fn wait(&self, path: &str, state: &str) -> Value {
        for _ in 0..600 {
            let task = self.get(path).await;
            if task["state"] == state {
                return task;
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
        let task = self.get(path).await;
        let last = task["steps"].as_array().unwrap().last().unwrap();
        panic!(
            "{} wanted {state}, got {} after {} ({})",
            self.agent, task["state"], last["kind"], last["code"]
        );
    }

    async fn say(&self, path: &str, text: &str, error: &str) {
        self.send(
            Method::POST,
            &format!("{path}/say"),
            json!({"text":text,"seen_route":if error.is_empty(){self.seen(&self.get(path).await).await}else{json!("old")}}),
            error,
        )
        .await;
    }

    fn check_usage(&self, expected: usize) {
        let ledger = Ledger::open(&Home::isolated_in(self.home.path())).unwrap();
        let records = ledger.records(0, now() + 1).unwrap();
        let tasks: Vec<_> = records
            .iter()
            .filter(|r| r.feature == Feature::Task)
            .collect();
        assert_eq!(tasks.len(), expected);
        assert!(
            tasks
                .iter()
                .all(|r| r.provider == self.route["provider"] && r.cost == Some(0))
        );
        assert_eq!(
            records
                .iter()
                .filter(|r| r.feature == Feature::Test)
                .count(),
            2
        );
    }
}

#[tokio::test]
async fn both_agents_approve_refuse_retry_resume_take_over_and_take_back() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        f.get("/plans?refresh=true").await;
        let limits = f
            .send(
                Method::PUT,
                &format!("/plans/{agent}"),
                json!({"keep_week":30,"stop_at_reserve":true}),
                "",
            )
            .await;
        assert!(limits["reserve"].is_object());
        fs::write(f.home.path().join("small"), "").unwrap();
        let preview = f
            .send(
                Method::POST,
                &format!("{}/task-models/preview", f.base),
                json!({"route":f.route,"permission":"manual"}),
                "",
            )
            .await;
        assert_eq!(preview["payer"], "local");
        assert_eq!(preview["warnings"], json!(["small_context", "tries_tools"]));
        let mut body = f.task("approve");
        body["seen_route"] = preview["seen_route"].clone();
        let path = f.begin(body).await;
        for allow in [false, true] {
            if allow {
                f.say(&path, "approve", "").await;
            }
            let asking = f.wait(&path, "asking").await;
            let request = asking["steps"]
                .as_array()
                .unwrap()
                .iter()
                .rev()
                .find(|step| step["kind"] == "request")
                .unwrap();
            f.send(
                Method::POST,
                &format!("{path}/answer"),
                json!({"request":request["id"],"allow":allow}),
                "",
            )
            .await;
            let done = f.wait(&path, if allow { "ready" } else { "failed" }).await;
            if !allow {
                assert_eq!(done["result"], "nothing_done");
            } else {
                assert!(done["result"].is_null());
            }
            assert_eq!(done["tokens"]["input"], if allow { 16 } else { 8 });
            assert_eq!(f.repo.path().join("answer.txt").exists(), allow);
        }
        f.check_usage(2);
        let models = f.get(&format!("{}/task-models", f.base)).await;
        assert_eq!(models["last"], f.route);
        let list = f.get(&format!("{}/tasks", f.base)).await;
        assert_eq!(list[0]["route"], f.route);
        assert_eq!(list[0]["bill"]["cost"], 0);
        f.send(Method::POST, &format!("{path}/discard"), json!({}), "")
            .await;
        assert!(!f.repo.path().join("answer.txt").exists());
        let mut body = f.task("work");
        body["permission"] = json!("auto");
        body["check"] = json!({"command":"test -f fixed && test -z \"$OWO_TASK_WORD$ANTHROPIC_AUTH_TOKEN$ANTHROPIC_API_KEY\"","rounds":1});
        let path = f.begin(body).await;
        let done = f.wait(&path, "ready").await;
        assert_eq!(done["tries"], 1);
        assert_eq!(done["bill"]["requests"], 2);
        assert_eq!(
            done["steps"].as_array().unwrap().last().unwrap()["outcome"],
            "done"
        );
        f.check_usage(4);
        f.send(Method::POST, &format!("{path}/accept"), json!({}), "")
            .await;
        assert!(f.repo.path().join("fixed").exists());
        f.service.quit().await;
        let digests = fs::read_to_string(f.home.path().join("digests")).unwrap();
        assert_eq!(
            digests
                .lines()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            4 * 4 // Four different credentials per turn.
        );
        let verified = std::process::Command::new("python3")
            .arg(f.home.path().join(agent))
            .arg("verify")
            .env_remove("ANTHROPIC_BASE_URL")
            .status()
            .unwrap();
        assert!(verified.success());
    }
}

#[path = "task_routes/lifetime.rs"]
mod lifetime;
#[path = "task_routes/review.rs"]
mod review;

#[tokio::test]
async fn both_agents_stop_disconnect_refuse_stale_settings_and_never_adopt_plain_text() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        let tasks = format!("{}/tasks", f.base);
        for (marker, code) in [
            ("limited", "ai_rate_limited"),
            ("no-tools", "relay_no_tools"),
        ] {
            let flag = f.home.path().join(marker);
            fs::write(&flag, "").unwrap();
            let mut task = f.task("work");
            task["seen_route"] = f.seen(&task).await;
            f.send(Method::POST, &tasks, task, code).await;
            fs::remove_file(flag).unwrap();
            assert!(f.get(&tasks).await.as_array().unwrap().is_empty());
        }
        let path = f.begin(f.task("only talk")).await;
        let failed = f.wait(&path, "failed").await;
        assert_eq!(failed["result"], "nothing_done");
        f.send(
            Method::POST,
            &format!("{path}/accept"),
            json!({}),
            "nothing_done",
        )
        .await;
        f.say(&path, "wait", "").await;
        let waiting = f.home.path().join("waiting");
        service::wait_for("child running", || {
            fs::read_to_string(&waiting).ok().filter(|s| !s.is_empty())
        });
        f.send(Method::POST, &format!("{path}/stop"), json!({}), "")
            .await;
        let stopped = f.wait(&path, "stopped").await;
        assert!(
            !stopped["steps"]
                .as_array()
                .unwrap()
                .iter()
                .any(|step| step["code"] == "task_cut_off")
        );
        assert_eq!(stopped["result"], "nothing_done");
        lifetime::gone(&waiting);
        f.say(&path, "drop-wire", "").await;
        assert_eq!(f.wait(&path, "stopped").await["result"], "nothing_done");
        f.send(
            Method::POST,
            &format!("{path}/accept"),
            json!({}),
            "nothing_done",
        )
        .await;
        f.configure(&f.url, format!("{}-other", key())).await;
        f.say(&path, "work", "relay_key_changed").await;
        f.configure(&format!("{}/new", f.url), key()).await;
        f.say(&path, "work", "relay_address_changed").await;
        f.configure(&f.url, key()).await;
        f.policy("local_only").await;
        f.say(&path, "work", "relay_policy_changed").await;
        let mut full = f.task("work");
        full["seen_route"] = json!("old");
        full["permission"] = json!("full");
        f.send(Method::POST, &tasks, full, "relay_local_full").await;
        f.configure("https://example.invalid", key()).await;
        let mut cloud = f.task("work");
        cloud["seen_route"] = json!("old");
        f.send(Method::POST, &tasks, cloud, "ai_local_only").await;
        f.configure(&f.url, key()).await;
        let rebound = f
            .send(
                Method::PUT,
                &format!("{path}/model"),
                json!({"route":f.route,"seen_route":f.seen(&f.task("work")).await}),
                "",
            )
            .await;
        assert!(rebound["conversation"].is_null());
        f.say(&path, "work", "").await;
        let done = f.wait(&path, "ready").await;
        assert_ne!(done["conversation"], failed["conversation"]);
        f.service.quit().await;
    }
}
