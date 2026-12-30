//! The first page of a repository on GitHub, with a small local server instead.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::hub::{FakeHub, answer};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use serde_json::json;

#[tokio::test]
async fn the_first_page_is_the_readme_with_its_pictures() {
    let repo = TestRepo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
    let hub = FakeHub::start(|line, _, _| match line {
        "GET /user" => answer(200, json!({ "login": "ann" })),
        // In lines, as GitHub sends it: "# Demo ✓\n".
        "GET /repos/ann/demo/readme" => answer(
            200,
            json!({ "path": "docs/README.md", "encoding": "base64", "content": "IyBEZW1v\nIOKckwo=\n" }),
        ),
        "GET /repos/ann/demo/contents/docs/a%20plan%3F.svg" => answer(200, json!("picture")),
        _ => answer(404, json!({ "message": "Not Found" })),
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_github(&hub.url, None);
    workspace.save_github_token("good").await.unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let (github, place) = workspace.on_github(&id).await.unwrap();
    let readme = github.readme(&place, None).await.unwrap().unwrap();
    assert_eq!(
        (readme.path.as_str(), readme.text.as_str()),
        ("docs/README.md", "# Demo ✓\n")
    );
    let picture = github.file(&place, "docs/a plan?.svg").await.unwrap();
    assert_eq!(picture, b"\"picture\"");
    // The author of a text must not reach other parts of the interface.
    for path in ["../../../user", "a//b", "", "docs/./x"] {
        let error = github.file(&place, path).await.unwrap_err();
        assert_eq!(error.code, "bad_path", "{path}");
    }
    let nobody = ("ann".to_owned(), "empty".to_owned());
    assert_eq!(github.readme(&nobody, None).await.unwrap(), None);
}
