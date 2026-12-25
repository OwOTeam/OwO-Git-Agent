//! Repositories in a folder take the place of those on github.com. Git thinks
//! that it talks through SSH, and a script answers with one from the folder.
//! `Site` says what GitHub knows about them.

use std::path::PathBuf;

use owo_git_domain::branch_rules::{Demand, Obstacle, Verdict};
use owo_git_engine::workspace::{Forecast, RulesAhead, Workspace};
use serde_json::{Value, json};

use super::TestRepo;
use super::hub::{Answer, FakeHub, answer, not_found};

/// A copy of `repo` as `place`, such as `ann/demo`.
pub fn hosted(repo: &TestRepo, place: &str) -> PathBuf {
    let folder = repo.path.with_file_name("hosted");
    let bare = folder.join(format!("{place}.git"));
    std::fs::create_dir_all(bare.parent().unwrap()).unwrap();
    repo.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);
    let script = repo.path.with_file_name("ssh.sh");
    // A shell on Windows wants these, too.
    let plain = |path: &PathBuf| path.to_str().unwrap().replace('\\', "/");
    let lines = [
        "for last; do :; done",
        &format!("cd '{}' && eval \"git ${{last#git-}}\"", plain(&folder)),
    ];
    std::fs::write(&script, lines.join("\n") + "\n").unwrap();
    let command = format!("sh '{}'", plain(&script));
    repo.git(&["config", "core.sshCommand", &command]);
    repo.git(&["config", "ssh.variant", "simple"]);
    bare
}

/// `main` follows `ann/demo` on GitHub.
pub fn on_github() -> TestRepo {
    let repo = TestRepo::new();
    hosted(&repo, "ann/demo");
    repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
    repo.git(&["fetch", "-q"]);
    repo.git(&["branch", "-q", "--set-upstream-to=origin/main", "main"]);
    repo
}

#[derive(Clone)]
pub struct Site {
    /// `ann/demo/main`, and the kinds of rules for it with a space between.
    pub rules: Vec<(&'static str, &'static str)>,
    pub bypass: &'static str,
    pub administrator: bool,
    /// Branches that exist, whatever the repository. The others are new.
    pub there: Vec<&'static str>,
    /// Older protection of `main`.
    pub older: Value,
    /// Older protection by pattern, for branches that are new.
    pub waiting: Value,
    pub tag_sets: Value,
    pub pull: Value,
}

impl Site {
    pub fn with(rules: &[(&'static str, &'static str)]) -> Self {
        Site {
            rules: rules.to_vec(),
            bypass: "never",
            administrator: true,
            there: vec!["main"],
            older: json!({ "branchProtectionRule": null, "refUpdateRule": null }),
            waiting: json!([]),
            tag_sets: json!([]),
            pull: Value::Null,
        }
    }

    pub async fn start(self) -> FakeHub {
        FakeHub::start(move |line, body, _| self.reply(line, body)).await
    }

    fn reply(&self, line: &str, body: &str) -> Answer {
        if line == "GET /user" {
            return answer(200, json!({ "login": "ann" }));
        }
        if line == "POST /graphql" {
            return answer(200, json!({ "data": { "repository": self.graphql(body) } }));
        }
        let Some((place, rest)) = split(line) else {
            return not_found();
        };
        if rest.is_empty() {
            return answer(200, json!({ "private": false }));
        }
        if rest.starts_with("rulesets?targets=tag&") {
            return answer(200, self.tag_sets.clone());
        }
        if rest == "rulesets/7" {
            let own = json!({ "name": "Keep it", "current_user_can_bypass": self.bypass });
            return answer(200, own);
        }
        let rest = rest.replace("%2F", "/");
        if let Some(name) = rest.strip_prefix("rules/branches/") {
            let name = name.split('?').next().unwrap();
            let wanted = format!("{place}/{name}");
            let kinds = self.rules.iter().filter(|(branch, _)| *branch == wanted);
            let kinds = kinds.flat_map(|(_, kinds)| kinds.split(' '));
            return answer(200, Value::Array(kinds.map(rule).collect()));
        }
        match rest.strip_prefix("branches/") {
            Some(name) if self.there.contains(&name) => {
                let wanted = format!("{place}/{name}");
                let by_rules = self.rules.iter().any(|(branch, _)| *branch == wanted);
                let older = name == "main" && !self.older["refUpdateRule"].is_null();
                answer(200, json!({ "protected": by_rules || older }))
            }
            _ => not_found(),
        }
    }

    fn graphql(&self, body: &str) -> Value {
        if body.contains("pullRequest(") {
            return json!({ "pullRequest": self.pull });
        }
        let count = self.waiting.as_array().unwrap().len();
        let older = match body.contains("refs/heads/main") {
            true => self.older.clone(),
            false => Value::Null,
        };
        json!({ "viewerCanAdminister": self.administrator, "ref": older,
            "branchProtectionRules": { "totalCount": count, "nodes": self.waiting } })
    }
}

/// `GET /repos/ann/demo/x` becomes `ann/demo` and `x`.
fn split(line: &str) -> Option<(&str, &str)> {
    let path = line.strip_prefix("GET /repos/")?;
    let mut slashes = path.match_indices('/').map(|(at, _)| at);
    slashes.next()?;
    Some(match slashes.next() {
        Some(at) => (&path[..at], &path[at + 1..]),
        None => (path, ""),
    })
}

fn rule(kind: &str) -> Value {
    let parameters = match kind {
        "pull_request" => {
            json!({ "required_approving_review_count": 2, "require_code_owner_review": true })
        }
        "required_status_checks" => {
            json!({ "required_status_checks": [{ "context": "build" }, { "context": "test" }] })
        }
        _ => Value::Null,
    };
    json!({ "type": kind, "ruleset_id": 7, "ruleset_source_type": "Repository",
        "ruleset_source": "ann/demo", "parameters": parameters })
}

pub async fn look(workspace: &Workspace, id: &str, plan: Value) -> Forecast {
    let plan = serde_json::from_value(plan).unwrap();
    workspace.forecast(id, &plan).await.unwrap()
}

/// What is said about the only branch that is sent.
pub async fn ahead(workspace: &Workspace, id: &str, plan: Value) -> RulesAhead {
    let found = look(workspace, id, plan).await;
    let [to] = &found.to[..] else {
        panic!("{:?}", found.to);
    };
    assert_eq!(to.rules.len(), 1);
    to.rules[0].clone()
}

pub fn push(mode: &str) -> Value {
    json!({ "does": "push", "mode": mode })
}

pub fn short(obstacles: &[Obstacle]) -> Vec<(Verdict, Demand)> {
    let each = obstacles.iter();
    each.map(|one| (one.verdict, one.rule.demand.clone()))
        .collect()
}
