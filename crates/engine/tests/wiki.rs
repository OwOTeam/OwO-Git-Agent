//! The wiki in a folder of the project and the one of GitHub, for which a
//! bare repository stands in.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::transfer::Kind;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{TransferOutcome, WikiPlace, WikiView, Workspace};
use tempfile::TempDir;

struct World {
    repo: TestRepo,
    folder: TempDir,
    workspace: Workspace,
    id: String,
}

impl World {
    async fn new() -> Self {
        let repo = TestRepo::new();
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path().join("home"));
        let workspace = Workspace::open(home)
            .unwrap()
            .with_wikis(folder.path().to_str().unwrap());
        let id = workspace.add(&repo.path).await.unwrap().id;
        World {
            repo,
            folder,
            workspace,
            id,
        }
    }

    async fn view(&self, place: WikiPlace) -> WikiView {
        self.workspace.wiki(&self.id, place).await.unwrap()
    }

    async fn code_of<T>(result: owo_git_engine::Result<T>) -> &'static str {
        result.err().unwrap().code
    }
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

fn paths(view: &WikiView) -> Vec<&str> {
    view.pages.iter().map(|page| page.path.as_str()).collect()
}

const HERE: WikiPlace = WikiPlace::Project;
const THERE: WikiPlace = WikiPlace::Github;

#[tokio::test]
async fn a_project_gets_a_wiki_in_a_folder() {
    let world = World::new().await;
    let (workspace, id) = (&world.workspace, world.id.as_str());
    let view = world.view(HERE).await;
    assert_eq!((view.folder.as_str(), view.pages.len()), ("wiki", 0));
    assert!(!view.on_github && view.here);

    let path = workspace
        .create_page(id, HERE, "Set up", "# Set up\n")
        .await
        .unwrap();
    assert_eq!(path, "Set-up.md");
    workspace
        .create_page(id, HERE, "Home", "Hi\n")
        .await
        .unwrap();
    let again = workspace.create_page(id, HERE, "Home", "other").await;
    assert_eq!(World::code_of(again).await, "git_exists");
    for bad in ["../out", ".git/x", "a:b"] {
        let result = workspace.create_page(id, HERE, bad, "").await;
        assert_eq!(World::code_of(result).await, "bad_page_name", "{bad}");
    }
    let view = world.view(HERE).await;
    assert_eq!(
        paths(&view),
        ["Home.md", "Set-up.md"],
        "the start comes first"
    );
    assert_eq!(view.changed, ["Home.md", "Set-up.md"]);

    // Something else is staged and has to stay out of the commit.
    world.repo.write("file.txt", "staged\n");
    world.repo.git(&["add", "file.txt"]);
    workspace
        .commit_wiki(id, HERE, "Write the wiki", &[], None)
        .await
        .unwrap();
    let names = world.repo.git(&["show", "--name-only", "--format=%s"]);
    assert_eq!(names, "Write the wiki\n\nwiki/Home.md\nwiki/Set-up.md");
    assert_eq!(
        world.repo.git(&["diff", "--cached", "--name-only"]),
        "file.txt"
    );
    let nothing = workspace.commit_wiki(id, HERE, "Again", &[], None).await;
    assert_eq!(World::code_of(nothing).await, "git_nothing_to_commit");
}

#[tokio::test]
async fn nothing_that_changed_elsewhere_is_lost() {
    let world = World::new().await;
    let (workspace, id) = (&world.workspace, world.id.as_str());
    world.repo.write("wiki/Home.md", "one\r\ntwo\r\nthree\r\n");
    world.repo.commit("wiki");
    let seen = lines("one\ntwo\nthree");
    let save = |new: &str| {
        let new = lines(new);
        let seen = seen.clone();
        async move { workspace.save_page(id, HERE, "Home.md", &seen, &new).await }
    };
    save("one\n2\nthree").await.unwrap();
    let bytes = std::fs::read(world.repo.path.join("wiki/Home.md")).unwrap();
    assert_eq!(bytes, b"one\r\n2\r\nthree\r\n", "line ends stay");
    assert_eq!(World::code_of(save("mine").await).await, "file_changed");

    let delete = workspace.delete_page(id, HERE, "Home.md", "one").await;
    assert_eq!(World::code_of(delete).await, "file_changed");
    world.repo.write("wiki/Other.md", "x");
    let taken = workspace.rename_page(id, HERE, "Home.md", "Other").await;
    assert_eq!(World::code_of(taken).await, "git_exists");
    let path = workspace
        .rename_page(id, HERE, "Home.md", "guide/Start here")
        .await;
    assert_eq!(path.unwrap(), "guide/Start-here.md");
    workspace
        .delete_page(id, HERE, "Other.md", "x")
        .await
        .unwrap();
    assert_eq!(paths(&world.view(HERE).await), ["guide/Start-here.md"]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_does_not_lead_out_of_the_project() {
    let world = World::new().await;
    let outside = world.folder.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    world.repo.write("wiki/Home.md", "x");
    std::os::unix::fs::symlink(&outside, world.repo.path.join("wiki/away")).unwrap();
    let result = world
        .workspace
        .create_page(&world.id, HERE, "away/Page", "x")
        .await;
    assert_eq!(World::code_of(result).await, "bad_path");
    let secret = outside.join("secret.txt");
    std::fs::write(&secret, "a\n").unwrap();
    let git = world.repo.engine();
    let (old, new) = (lines("a"), lines("b"));
    let result = git.edit_lines("wiki/away/secret.txt", 1, &old, &new).await;
    assert_eq!(World::code_of(result).await, "bad_path");
    assert_eq!(std::fs::read(&secret).unwrap(), b"a\n");
    std::fs::remove_file(secret).unwrap();
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
}

#[tokio::test]
async fn the_wiki_of_github_goes_back_and_forth() {
    let world = World::new().await;
    let (workspace, id) = (&world.workspace, world.id.as_str());
    let off = workspace.wiki(id, THERE).await;
    assert_eq!(World::code_of(off).await, "not_on_github");
    world
        .repo
        .git(&["remote", "add", "origin", "https://github.com/ann/Demo.git"]);
    assert!(!world.view(THERE).await.here);
    assert_eq!(
        World::code_of(workspace.sync_wiki(id, &[], None).await).await,
        "wiki_missing"
    );

    // Somebody creates the first page on the web.
    let web = TestRepo::empty();
    web.write("Home.md", "one\ntwo\nthree\n");
    web.commit("first");
    let bare = world.folder.path().join("ann/Demo.wiki.git");
    web.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);
    web.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    workspace.sync_wiki(id, &[], None).await.unwrap();
    let transfer = workspace.transfers().pop().unwrap();
    assert_eq!(transfer.kind, Kind::Wiki);
    assert_eq!(transfer.end.unwrap().outcome, TransferOutcome::Done);
    let view = world.view(THERE).await;
    assert!(view.here && view.on_github);
    assert_eq!(paths(&view), ["Home.md"]);
    assert_eq!(
        view.url.as_deref(),
        Some("https://github.com/ann/Demo/wiki")
    );

    // The project has its own address, and so has its wiki.
    let clone = workspace.home().data.join("wikis/ann/demo");
    let clone = clone.to_str().unwrap();
    let address = web.git(&["-C", clone, "config", "--local", "user.email"]);
    assert_eq!(address, "test@example.com");
    // Both sides change, in different places.
    web.write("Extra.md", "x\n");
    web.commit("from the web");
    web.git(&["push", "-q", "origin", "main"]);
    let (old, new) = (lines("one\ntwo\nthree"), lines("one\ntwo\n3"));
    workspace
        .save_page(id, THERE, "Home.md", &old, &new)
        .await
        .unwrap();
    assert_eq!(
        World::code_of(workspace.sync_wiki(id, &[], None).await).await,
        "git_dirty"
    );
    workspace
        .commit_wiki(id, THERE, "Shorter", &[], None)
        .await
        .unwrap();
    workspace.sync_wiki(id, &[], None).await.unwrap();
    let view = world.view(THERE).await;
    assert_eq!((view.ahead, view.behind), (0, 0));
    assert_eq!(paths(&view), ["Home.md", "Extra.md"]);
    web.git(&["pull", "-q", "--ff-only", "origin", "main"]);
    assert_eq!(web.read("Home.md"), "one\ntwo\n3\n");

    // Now in the same place: nothing is changed and nothing is lost.
    web.write("Home.md", "one\ntwo\nweb\n");
    web.commit("web");
    web.git(&["push", "-q", "origin", "main"]);
    let (old, new) = (lines("one\ntwo\n3"), lines("one\ntwo\nhere"));
    workspace
        .save_page(id, THERE, "Home.md", &old, &new)
        .await
        .unwrap();
    workspace
        .commit_wiki(id, THERE, "Here", &[], None)
        .await
        .unwrap();
    assert_eq!(
        World::code_of(workspace.sync_wiki(id, &[], None).await).await,
        "wiki_conflict"
    );
    let text = workspace.wiki_file(id, THERE, "Home.md").await.unwrap();
    // Git for Windows may end the lines in its own way.
    let text = String::from_utf8(text.to_vec()).unwrap();
    assert_eq!(lines(&text), ["one", "two", "here"]);
    let view = world.view(THERE).await;
    assert_eq!((view.ahead, view.behind), (1, 1));
}
