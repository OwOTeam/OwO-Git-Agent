//! The older protection of branches counts in the forecast of a push as well,
//! also if GitHub only shows a part of it.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::hosted::{Site, ahead, on_github, push, short};
use common::hub::open;
use owo_git_domain::branch_rules::{Demand, Origin, Verdict};
use owo_git_engine::workspace::Told;
use serde_json::{Value, json};

/// `main` gets a merge commit without a signature.
fn merged() -> TestRepo {
    let repo = on_github();
    repo.git(&["switch", "-q", "-c", "side"]);
    repo.write("b.txt", "1\n");
    repo.commit("feat: side");
    repo.git(&["switch", "-q", "main"]);
    repo.write("a.txt", "1\n");
    repo.commit("feat: main");
    repo.git(&["merge", "-q", "--no-edit", "side"]);
    repo
}

#[tokio::test]
async fn the_older_protection_counts_as_well() {
    let whole = json!({ "pattern": "ma*", "isAdminEnforced": true, "allowsForcePushes": false,
        "allowsDeletions": true, "requiresLinearHistory": true });
    let older = Site {
        older: json!({ "branchProtectionRule": whole, "refUpdateRule": null }),
        ..Site::with(&[("ann/demo/main", "required_signatures")])
    };
    let hub = older.start().await;
    let repo = merged();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = ahead(&workspace, &id, push("normal")).await;
    assert_eq!(found.told, Told::All);
    let both = [
        (Verdict::Blocked, Demand::Signatures),
        (Verdict::Blocked, Demand::NoMergeCommits),
    ];
    assert_eq!(short(&found.obstacles), both);
    let [_, older] = &found.obstacles[..] else {
        panic!("{:?}", found.obstacles);
    };
    let page = "https://github.com/ann/demo/settings/branches";
    assert_eq!((older.origin, older.page.as_str()), (Origin::Older, page));
}

#[tokio::test]
async fn a_part_of_the_older_protection_is_called_a_part() {
    let part = json!({ "pattern": "main", "allowsForcePushes": false, "allowsDeletions": false,
        "requiresLinearHistory": true, "viewerCanPush": true });
    let site = Site {
        administrator: false,
        older: json!({ "branchProtectionRule": null, "refUpdateRule": part }),
        ..Site::with(&[])
    };
    let hub = site.start().await;
    let repo = merged();
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = ahead(&workspace, &id, push("normal")).await;
    assert_eq!(found.told, Told::Part);
    // The account could be on a list of exceptions.
    let perhaps = [(Verdict::Maybe, Demand::NoMergeCommits)];
    assert_eq!(short(&found.obstacles), perhaps);
    // It could not open the settings.
    assert_eq!(found.obstacles[0].page, "");
}

#[tokio::test]
async fn an_older_rule_can_wait_for_a_new_branch() {
    let rule = |number: u32, pattern: &str, creations: bool| {
        json!({ "databaseId": number, "pattern": pattern, "isAdminEnforced": true,
            "allowsForcePushes": true, "allowsDeletions": true, "blocksCreations": creations,
            "requiresLinearHistory": !creations })
    };
    let waiting = [
        rule(3, "release/*", false),
        rule(2, "rel*/*", true),
        rule(1, "*", false),
    ];
    let site = |administrator: bool, waiting: Value| Site {
        administrator,
        waiting,
        ..Site::with(&[])
    };
    let repo = merged();
    repo.git(&["switch", "-q", "-c", "release/1"]);
    let hub = site(true, json!(waiting)).start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = ahead(&workspace, &id, push("normal")).await;
    assert_eq!(found.told, Told::All);
    // Only the oldest of those that fit counts. Administrators may do it.
    let creation = [(Verdict::Excepted, Demand::NoCreation)];
    assert_eq!(short(&found.obstacles), creation);

    // Others do not get to see such rules, so silence proves nothing.
    let hub = site(false, json!([])).start().await;
    let (_folder, workspace, id) = open(&hub, &repo).await;
    let found = ahead(&workspace, &id, push("normal")).await;
    assert_eq!((found.told, found.obstacles), (Told::Part, vec![]));
}
