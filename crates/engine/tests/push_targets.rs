//! Where a push really goes, whatever the settings of Git say, and which rules
//! of GitHub it meets there.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::hosted::{Site, hosted, look, on_github, push, short};
use common::hub::open;
use owo_git_domain::branch_rules::{Demand, Verdict};
use owo_git_engine::workspace::{Forecast, Told};
use serde_json::json;

const FORK: &str = "git@github.com:eva/demo.git";

fn commit(repo: &TestRepo, file: &str) {
    repo.write(file, "1\n");
    repo.commit(&format!("feat: {file}"));
}

/// Address, branch and what is in the way.
type Sent<'a> = (&'a str, &'a str, Vec<(Verdict, Demand)>);

/// The same for everything that is sent.
fn all(found: &Forecast) -> Vec<Sent<'_>> {
    let mut all = Vec::new();
    for to in &found.to {
        assert!(to.github, "{}", to.url);
        for rules in &to.rules {
            assert_eq!(rules.told, Told::All);
            let address = to.url.rsplit(':').next().unwrap();
            all.push((address, rules.branch.as_str(), short(&rules.obstacles)));
        }
    }
    all
}

#[tokio::test]
async fn a_branch_that_follows_another_one_can_go_to_its_own() {
    let repo = on_github();
    let site = Site::with(&[("ann/demo/main", "update"), ("ann/demo/topic", "creation")]);
    let hub = site.start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.git(&["switch", "-q", "-c", "topic", "--track", "origin/main"]);
    repo.git(&["config", "push.default", "current"]);
    commit(&repo, "a.txt");
    let found = look(&workspace, &id, push("normal")).await;
    assert_eq!(found.to[0].branches, ["topic"]);
    let new = vec![(Verdict::Blocked, Demand::NoCreation)];
    assert_eq!(all(&found), [("ann/demo.git", "topic", new.clone())]);
    // The preview of a merge speaks about the same push.
    commit(&repo, "b.txt");
    let after = workspace.rules_after(&id, "origin/main").await.unwrap();
    let after = after.unwrap();
    assert_eq!(after.branch, "topic");
    assert_eq!(short(&after.merge), new);

    repo.git(&["config", "push.default", "upstream"]);
    let found = look(&workspace, &id, push("normal")).await;
    let update = vec![(Verdict::Blocked, Demand::NoUpdate)];
    assert_eq!(all(&found), [("ann/demo.git", "main", update)]);
    let after = workspace.rules_after(&id, "origin/main").await.unwrap();
    assert_eq!(after.unwrap().branch, "main");
}

#[tokio::test]
async fn a_fork_has_rules_of_its_own() {
    let repo = on_github();
    hosted(&repo, "eva/demo");
    repo.git(&["remote", "add", "fork", FORK]);
    repo.git(&["fetch", "-q", "fork"]);
    repo.git(&["config", "remote.pushDefault", "fork"]);
    let site = Site::with(&[
        ("ann/demo/main", "update"),
        ("eva/demo/main", "required_signatures"),
    ]);
    let hub = site.start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    commit(&repo, "a.txt");
    let found = look(&workspace, &id, push("normal")).await;
    assert_eq!(found.to[0].remote, "fork");
    let unsigned = vec![(Verdict::Blocked, Demand::Signatures)];
    assert_eq!(all(&found), [("eva/demo.git", "main", unsigned.clone())]);
    // The picture moves the branch there, too.
    let after = found.rehearsal.unwrap().after;
    let at = |name: &str| {
        let mut pointers = after.pointers.iter();
        let found = pointers.find(|pointer| pointer.name.ends_with(name));
        found.map(|pointer| pointer.commit.clone())
    };
    assert_eq!(at("remotes/fork/main"), Some(repo.head()));
    assert_ne!(at("remotes/origin/main"), Some(repo.head()));

    repo.git(&["branch", "-q", "side", "HEAD~1"]);
    let after = workspace.rules_after(&id, "side").await.unwrap().unwrap();
    assert_eq!(short(&after.merge), unsigned);
}

#[tokio::test]
async fn several_branches_and_several_addresses() {
    let repo = on_github();
    repo.git(&["branch", "-q", "topic"]);
    repo.git(&["push", "-q", "origin", "topic"]);
    repo.git(&["config", "push.default", "matching"]);
    let site = Site::with(&[
        ("ann/demo/main", "deletion"),
        ("ann/demo/topic", "update"),
        ("eva/demo/main", "update"),
    ]);
    let site = Site {
        there: vec!["main", "topic"],
        ..site
    };
    let hub = site.start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.git(&["switch", "-q", "topic"]);
    commit(&repo, "a.txt");
    repo.git(&["switch", "-q", "main"]);
    commit(&repo, "b.txt");
    let found = look(&workspace, &id, push("normal")).await;
    assert_eq!(found.to[0].branches, ["main", "topic"]);
    let update = || vec![(Verdict::Blocked, Demand::NoUpdate)];
    let ours = [
        ("ann/demo.git", "main", vec![]),
        ("ann/demo.git", "topic", update()),
    ];
    assert_eq!(all(&found), ours);

    // The second one only has `main`.
    let second = hosted(&repo, "eva/demo");
    let second = second.to_str().unwrap();
    repo.git(&[
        "--git-dir",
        second,
        "update-ref",
        "refs/heads/main",
        "main~1",
    ]);
    repo.git(&["--git-dir", second, "update-ref", "-d", "refs/heads/topic"]);
    for address in ["git@github.com:ann/demo.git", FORK] {
        repo.git(&["remote", "set-url", "--add", "--push", "origin", address]);
    }
    let found = look(&workspace, &id, push("normal")).await;
    let both = [&ours[..], &[("eva/demo.git", "main", update())]].concat();
    assert_eq!(all(&found), both);
}

#[tokio::test]
async fn a_shortened_address_is_still_the_one_on_github() {
    let repo = on_github();
    repo.git(&["config", "url.git@github.com:.insteadOf", "gh:"]);
    repo.git(&["remote", "set-url", "origin", "gh:ann/demo.git"]);
    let hub = Site::with(&[("ann/demo/main", "update")]).start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    commit(&repo, "a.txt");
    let found = look(&workspace, &id, push("normal")).await;
    let update = vec![(Verdict::Blocked, Demand::NoUpdate)];
    assert_eq!(all(&found), [("ann/demo.git", "main", update.clone())]);
    repo.git(&["branch", "-q", "side", "HEAD~1"]);
    let after = workspace.rules_after(&id, "side").await.unwrap().unwrap();
    assert_eq!(short(&after.merge), update);
}

/// In a clone of one branch, nothing is known about the others.
#[tokio::test]
async fn the_server_knows_whether_a_branch_is_new() {
    let repo = on_github();
    repo.git(&["switch", "-q", "-c", "topic"]);
    commit(&repo, "a.txt");
    repo.git(&["push", "-q", "origin", "topic"]);
    let only = "+refs/heads/main:refs/remotes/origin/main";
    repo.git(&["config", "remote.origin.fetch", only]);
    repo.git(&["update-ref", "-d", "refs/remotes/origin/topic"]);
    commit(&repo, "b.txt");
    let kinds = "creation update required_linear_history";
    let site = Site {
        there: vec!["main", "topic"],
        ..Site::with(&[("ann/demo/topic", kinds)])
    };
    let hub = site.start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = look(&workspace, &id, push("normal")).await;
    let update = (Verdict::Blocked, Demand::NoUpdate);
    assert_eq!(
        all(&found),
        [("ann/demo.git", "topic", vec![update.clone()])]
    );

    // Without asking the server for its commits, a merge is counted, but it
    // could be there already.
    repo.git(&["switch", "-q", "main"]);
    commit(&repo, "c.txt");
    repo.git(&["switch", "-q", "topic"]);
    let after = workspace.rules_after(&id, "main").await.unwrap().unwrap();
    let merges = (Verdict::Maybe, Demand::NoMergeCommits);
    assert_eq!(short(&after.merge), [update, merges]);
}

#[tokio::test]
async fn rules_for_tags_are_named_but_not_judged() {
    let repo = on_github();
    let set = |id: u32, target: &str, enforcement: &str| {
        json!({ "id": id, "name": format!("Set {id}"), "target": target,
            "enforcement": enforcement, "source_type": "Repository", "source": "ann/demo" })
    };
    let sets = [
        set(3, "tag", "active"),
        set(4, "tag", "disabled"),
        set(5, "branch", "active"),
    ];
    let site = Site {
        tag_sets: json!(sets),
        ..Site::with(&[])
    };
    let hub = site.start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    repo.git(&["tag", "--no-sign", "v1"]);
    let tags = json!({ "does": "push_tags", "names": ["v1"] });
    let found = look(&workspace, &id, tags).await;
    assert!(found.to[0].branches.is_empty());
    let rules = &found.to[0].rules[0];
    assert_eq!((rules.branch.as_str(), rules.told), ("", Told::All));
    let perhaps = [(Verdict::Maybe, Demand::ForTags)];
    assert_eq!(short(&rules.obstacles), perhaps);
    assert_eq!(rules.obstacles[0].set, "Set 3");
    let page = "https://github.com/ann/demo/rules/3";
    assert_eq!(rules.obstacles[0].page, page);
}

#[tokio::test]
async fn without_a_preview_the_question_still_says_where_it_goes() {
    let repo = on_github();
    let hub = Site::with(&[("ann/demo/main", "update")]).start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let mut settings = workspace.settings();
    settings.rehearse.on = false;
    workspace.save_settings(settings).unwrap();
    commit(&repo, "a.txt");
    let found = look(&workspace, &id, push("normal")).await;
    assert!(found.rehearsal.is_none() && !found.nothing);
    let update = vec![(Verdict::Blocked, Demand::NoUpdate)];
    assert_eq!(all(&found), [("ann/demo.git", "main", update)]);
}

#[tokio::test]
async fn tags_go_to_the_remote_that_was_chosen_also_in_several_parts() {
    let repo = on_github();
    hosted(&repo, "eva/demo");
    repo.git(&["remote", "add", "fork", FORK]);
    let hub = Site::with(&[]).start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    // Too long for one command, but one place for the user.
    let names: Vec<String> = (0..120).map(|n| format!("{}{n}", "v".repeat(90))).collect();
    for name in &names {
        repo.git(&["update-ref", &format!("refs/tags/{name}"), "HEAD"]);
    }
    let tags = json!({ "does": "push_tags", "names": names, "remote": "fork" });
    let found = look(&workspace, &id, tags).await;
    assert_eq!(found.to.len(), 1);
    assert_eq!(found.to[0].remote, "fork");
    assert!(found.to[0].url.ends_with("eva/demo.git"));
    assert!(!found.nothing);
}
