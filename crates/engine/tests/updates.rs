//! New versions: what is offered, and what is refused.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

use common::hub::{Answer, FakeHub, answer};
use minisign::KeyPair;
use owo_git_domain::release::{own, package};
use owo_git_engine::store::Home;
use owo_git_engine::update::Source;
use owo_git_engine::workspace::Workspace;
use serde_json::{Value, json};
use tempfile::TempDir;

fn bytes(body: Vec<u8>) -> Answer {
    Answer {
        status: 200,
        headers: Vec::new(),
        body,
    }
}

fn sign(keys: &KeyPair, content: &[u8], about: &str) -> Vec<u8> {
    let comment = format!("timestamp:1\tfile:{about}\thashed");
    let signed = minisign::sign(Some(&keys.pk), &keys.sk, content, Some(&comment), None);
    signed.unwrap().to_string().into_bytes()
}

/// The name of the archive for this system, or of one for Linux.
fn names(tag: &str) -> Option<(String, String)> {
    let package = package(tag, std::env::consts::OS, std::env::consts::ARCH)?;
    let ending = if cfg!(windows) { "zip" } else { "tar.gz" };
    Some((package.clone(), format!("{package}.{ending}")))
}

/// Packed by the program of the system, as the release process does it.
fn pack(folder: &Path, package: &str, name: &str) -> Vec<u8> {
    let place = folder.join(package);
    std::fs::create_dir_all(place.join("window")).unwrap();
    std::fs::write(place.join("owo-git-agent"), "the program").unwrap();
    std::fs::write(place.join("window/one"), "the window").unwrap();
    let done = Command::new("tar")
        .current_dir(folder)
        .args(["-a", "-c", "-f", name, package])
        .status();
    assert!(done.unwrap().success());
    std::fs::read(folder.join(name)).unwrap()
}

/// Contents by name.
type Files = Vec<(String, Vec<u8>)>;

struct Shop {
    hub: FakeHub,
    keys: KeyPair,
    folder: TempDir,
    /// What `latest` answers, by the address of the server.
    release: Arc<Mutex<Value>>,
    files: Arc<Mutex<Files>>,
}

impl Shop {
    async fn open() -> Self {
        let release: Arc<Mutex<Value>> = Arc::default();
        let files: Arc<Mutex<Files>> = Arc::default();
        let (known, stock) = (Arc::clone(&release), Arc::clone(&files));
        let hub = FakeHub::start(move |line, _, _| {
            if line == "GET /repos/OwOTeam/OwO-Git-Agent/releases/latest" {
                let release = known.lock().unwrap().clone();
                return match release {
                    Value::Null => answer(404, json!({ "message": "Not Found" })),
                    release => answer(200, release),
                };
            }
            let name = line.trim_start_matches("GET /file/");
            let stock = stock.lock().unwrap();
            let found = stock.iter().find(|(known, _)| known == name);
            found.map_or(answer(404, json!({})), |(_, content)| {
                bytes(content.clone())
            })
        })
        .await;
        Shop {
            hub,
            keys: KeyPair::generate_unencrypted_keypair(Default::default()).unwrap(),
            folder: tempfile::tempdir().unwrap(),
            release,
            files,
        }
    }

    fn sell(&self, tag: &str, files: Files) {
        let assets: Vec<Value> = files
            .iter()
            .map(|(name, content)| {
                let url = format!("{}/file/{name}", self.hub.url);
                json!({ "name": name, "size": content.len(), "browser_download_url": url })
            })
            .collect();
        *self.release.lock().unwrap() = json!({
            "tag_name": tag, "body": "### Better\n", "published_at": "2026-12-24T09:00:00Z", "assets": assets,
        });
        *self.files.lock().unwrap() = files;
    }

    fn source(&self) -> Source {
        Source::at(&self.hub.url, Some(&self.keys.pk.to_base64()))
    }

    fn workspace(&self) -> Workspace {
        let home = Home::isolated_in(self.folder.path().join("home"));
        Workspace::open(home).unwrap().with_updates(self.source())
    }
}

#[tokio::test]
async fn tells_once_of_a_newer_version() {
    let shop = Shop::open().await;
    let workspace = shop.workspace();
    assert!(workspace.update_is_due());
    // Nothing was released yet.
    let news = workspace.check_for_update().await.unwrap();
    assert!(news.checked_at.is_some() && news.found.is_none());
    assert!(!workspace.update_is_due());
    for old in [own(), "0.0.1", "99.0.0-beta"] {
        shop.sell(&format!("v{old}"), Vec::new());
        let news = workspace.check_for_update().await.unwrap();
        assert_eq!(news.found, None, "{old}");
    }
    shop.sell("v99.0.0", Vec::new());
    let news = workspace.check_for_update().await.unwrap();
    let found = news.found.unwrap();
    assert_eq!(
        (found.version.as_str(), found.notes.as_str()),
        ("99.0.0", "### Better\n")
    );
    assert!(found.archive.is_none() && !news.told);
    workspace.update_was_seen();
    // Still known after a new start, without asking again.
    let again = shop.workspace().update_news();
    assert!(again.told && again.found.unwrap().version == "99.0.0");
    // GitHub does not learn who asks.
    for request in shop.hub.asked("GET /repos") {
        assert!(!request.to_lowercase().contains("authorization"));
    }
}

#[tokio::test]
async fn the_next_start_knows_whether_the_installation_worked() {
    let shop = Shop::open().await;
    shop.workspace().update_begins("99.0.0");
    let result = shop.workspace().update_news().result.unwrap();
    assert!(!result.succeeded && result.version == "99.0.0" && !result.seen);
    let workspace = shop.workspace();
    workspace.update_begins(own());
    workspace.update_was_seen();
    assert!(workspace.update_news().result.unwrap().seen);
    let result = shop.workspace().update_news().result.unwrap();
    assert!(result.succeeded && !result.seen);
}

#[tokio::test]
async fn unpacks_only_what_was_signed_for_this_file() {
    let Some((package, name)) = names("v99.0.0") else {
        return;
    };
    let shop = Shop::open().await;
    let source = shop.source();
    let content = pack(shop.folder.path(), &package, &name);
    let target = shop.folder.path().join("new");
    let with = async |file: Vec<u8>, signature: Vec<u8>| {
        let signed = (format!("{name}.minisig"), signature);
        shop.sell("v99.0.0", vec![(name.clone(), file), signed]);
        let release = source.latest().await.unwrap().unwrap();
        let archive = release.archive.unwrap();
        source.fetch(&archive, &target, |_| {}).await
    };
    let good = sign(&shop.keys, &content, &name);
    let place = with(content.clone(), good.clone()).await.unwrap();
    assert_eq!(place, target.join(&package));
    let read = |file: &str| std::fs::read_to_string(place.join(file)).unwrap();
    assert_eq!(
        (read("owo-git-agent"), read("window/one")),
        ("the program".into(), "the window".into())
    );
    assert!(!target.join("archive").exists());

    let mut changed = content.clone();
    changed[20] ^= 1;
    let other = KeyPair::generate_unencrypted_keypair(Default::default()).unwrap();
    // The signature of an old version, offered as a new one.
    let old = sign(&shop.keys, &content, &name.replace("99.0.0", "0.0.1"));
    for (file, signature) in [
        (changed, good.clone()),
        (content.clone(), sign(&other, &content, &name)),
        (content.clone(), old),
        (content.clone(), b"nothing".to_vec()),
    ] {
        let refused = with(file, signature).await.unwrap_err();
        assert_eq!(refused.code, "update_not_signed", "{}", refused.detail);
        assert!(!target.join(&package).exists());
    }
    // Signed, but not an archive.
    let wrong = with(b"text".to_vec(), sign(&shop.keys, b"text", &name)).await;
    assert_eq!(wrong.unwrap_err().code, "update_incomplete");
    // Without a signature or without a key, there is nothing to install.
    shop.sell("v99.0.0", vec![(name.clone(), content)]);
    let release = source.latest().await.unwrap().unwrap();
    assert!(release.archive.is_none() && !Source::at(&shop.hub.url, None).has_key());
}
