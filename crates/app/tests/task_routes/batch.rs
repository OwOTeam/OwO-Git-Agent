//! Several pieces of work for one model. The user agrees once, and that also
//! counts for the item that begins later, after the trial.

use super::super::{Fixture, Method, json, review::git};
use serde_json::Value;
use std::time::Duration;

impl Fixture {
    async fn until_ready(&self, item: usize) -> Value {
        for _ in 0..600 {
            let batch = self.get(&format!("{}/batches", self.base)).await[0].clone();
            let one = &batch["items"][item];
            assert_ne!(one["standing"]["state"], "held", "{one}");
            if one["task"]["state"] == "ready" {
                return one.clone();
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
        panic!("{}", self.get(&format!("{}/batches", self.base)).await);
    }
}

#[tokio::test]
async fn one_yes_counts_for_all_items_of_the_same_model() {
    for agent in ["claude", "codex"] {
        let f = Fixture::new(agent).await;
        git(&f, &["config", "user.name", "Test"]);
        git(&f, &["config", "user.email", "test@example.invalid"]);
        git(&f, &["commit", "--allow-empty", "-m", "init"]);
        let batches = format!("{}/batches", f.base);
        // The agent follows from the route, whatever the page says.
        let item = |id: u32, after: &[u32]| json!({"id":id,"title":format!("work {id}"),"after":after,"who":{"agent":"codex","route":f.route}});
        let list = json!({"permission":"auto","items":[item(1, &[]), item(2, &[]), item(3, &[1])]});
        let batch = f.send(Method::POST, &batches, list, "").await;
        assert_eq!(batch["items"][0]["item"]["who"]["agent"], agent);
        let start = format!("{batches}/{}/start", batch["id"].as_str().unwrap());

        // Without a preview, nobody has agreed to anything.
        let held = f.send(Method::POST, &start, json!({"version":1}), "").await;
        for one in held["items"].as_array().unwrap() {
            assert_eq!(one["standing"]["why"]["code"], "relay_choice_changed");
        }
        assert_eq!(f.get(&format!("{}/tasks", f.base)).await, json!([]));

        let receipt = f.seen(&json!({"permission":"auto","route":f.route})).await;
        let seen: Vec<Value> = (1..=3)
            .map(|item| json!({"item":item,"route":receipt}))
            .collect();
        f.send(Method::POST, &start, json!({"version":1,"seen":seen}), "")
            .await;
        let first = f.until_ready(0).await;
        f.until_ready(1).await;
        let task = first["task"]["id"].as_str().unwrap();
        let accept = format!("{}/tasks/{task}/accept", f.base);
        f.send(Method::POST, &accept, json!({"message":"feat: one"}), "")
            .await;
        let branch = first["task"]["branch"].as_str().unwrap();
        git(&f, &["merge", "-q", branch]);
        let last = f.until_ready(2).await;
        let last = format!("{}/tasks/{}", f.base, last["task"]["id"].as_str().unwrap());
        assert_eq!(f.get(&last).await["route"], f.route);
        // What the user agreed to is written down, the key never is.
        let saved = std::fs::read_dir(f.home.path().join("batches")).unwrap();
        for file in saved {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(!text.contains(&super::super::key()));
        }
        f.service.quit().await;
    }
}
