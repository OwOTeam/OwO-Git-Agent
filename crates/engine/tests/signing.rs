//! Signatures, tags and the GitHub account, with throwaway keys, a fake `gh`
//! and a small local server instead of GitHub.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::signature::{SignatureKind, SignatureState};
use owo_git_engine::git::{ConfigScope, NewTag};
use owo_git_engine::gpg::Gpg;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{AccountSource, SigningChange, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn script(path: &Path, text: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A repository whose GnuPG keeps its keys in a temporary folder.
struct Signed {
    repo: TestRepo,
    folder: TempDir,
    key: String,
}

impl Signed {
    async fn new() -> Self {
        let repo = TestRepo::new();
        let folder = tempfile::tempdir().unwrap();
        let keys = folder.path().join("keys");
        std::fs::create_dir(&keys).unwrap();
        std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o700)).unwrap();
        let gpg = folder.path().join("gpg");
        let command = format!("exec gpg --homedir '{}' \"$@\"", keys.display());
        script(&gpg, &command);
        repo.git(&["config", "gpg.program", gpg.to_str().unwrap()]);
        let key = Gpg::of(&repo.engine())
            .await
            .unwrap()
            .create("Test", "test@example.com", false)
            .await
            .unwrap();
        repo.git(&["config", "user.signingkey", &key]);
        Signed { repo, folder, key }
    }
}

fn tag(name: &str, sign: bool) -> NewTag {
    NewTag {
        name: name.to_owned(),
        target: None,
        message: String::new(),
        sign,
    }
}

#[tokio::test]
async fn tells_signed_from_unsigned() {
    let signed = Signed::new().await;
    let repo = &signed.repo;
    let git = repo.engine();
    let plain = repo.head();
    repo.write("file.txt", "signed\n");
    repo.git(&["commit", "-q", "-S", "-a", "-m", "signed"]);
    let good = repo.head();
    git.create_tag(&tag("v1", true)).await.unwrap();
    let tag_id = git.tags().await.unwrap()[0].id.clone();

    let ids = [good.clone(), plain, tag_id, "0".repeat(40)];
    let found = git.signatures(&ids).await.unwrap();
    let states: Vec<_> = found.iter().map(|item| item.state).collect();
    assert_eq!(
        states,
        [
            SignatureState::Good,
            SignatureState::Unsigned,
            SignatureState::Good
        ],
        "in the order of the question, without unknown ids"
    );
    assert_eq!(found[0].key.as_deref(), Some(signed.key.as_str()));
    assert_eq!(found[2].signer.as_deref(), Some("Test <test@example.com>"));

    // Somebody else, who does not have the key.
    let empty = signed.folder.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let other = signed.folder.path().join("other-gpg");
    let command = format!("exec gpg --homedir '{}' \"$@\"", empty.display());
    script(&other, &command);
    repo.git(&["config", "gpg.program", other.to_str().unwrap()]);
    let found = git.signatures(&ids).await.unwrap();
    assert_eq!(found[0].state, SignatureState::Unknown);
    assert_eq!(found[2].state, SignatureState::Unknown);
    assert_eq!(found[2].kind, Some(SignatureKind::OpenPgp));
    assert!(git.signatures(&["HEAD".to_owned()]).await.is_err());
}

#[tokio::test]
async fn an_unsigned_tag_is_held_back_until_it_is_signed_or_allowed() {
    let signed = Signed::new().await;
    let repo = &signed.repo;
    repo.with_remote();
    let git = repo.engine();
    // The choice in the interface wins over the settings.
    repo.git(&["config", "tag.gpgSign", "true"]);
    let mut first = tag("release/v1", false);
    first.message = "First\n\n# not a comment".to_owned();
    git.create_tag(&first).await.unwrap();
    git.create_tag(&tag("light", false)).await.unwrap();
    let tags = git.tags().await.unwrap();
    assert!(tags.iter().all(|tag| tag.signature.is_none()));

    let names = ["release/v1".to_owned(), "light".to_owned()];
    let error = git.push_tags(&names, None, false).await.unwrap_err();
    assert_eq!(error.code, "tag_unsigned");
    assert_eq!(error.detail, "release/v1\nlight");
    assert!(git.remote_tags("origin", false).await.unwrap().is_empty());

    git.sign_tag("release/v1").await.unwrap();
    git.push_tags(&names[..1], None, false).await.unwrap();
    git.push_tags(&names[1..], None, true).await.unwrap();
    assert_eq!(git.remote_tags("origin", false).await.unwrap().len(), 2);
    let text = repo.git(&["cat-file", "tag", "release/v1"]);
    assert!(
        text.contains("First\n\n# not a comment\n-----BEGIN PGP"),
        "{text}"
    );

    // Signing after publishing gives another object, which is refused.
    git.sign_tag("light").await.unwrap();
    let error = git.push_tags(&names[1..], None, false).await.unwrap_err();
    assert_eq!(error.code, "git_tag_on_remote");
}

#[tokio::test]
async fn a_deleted_tag_comes_back_with_its_signature() {
    let signed = Signed::new().await;
    let git = signed.repo.engine();
    git.create_tag(&tag("v1", true)).await.unwrap();
    let before = git.tags().await.unwrap();
    let id = git.delete_tag("v1").await.unwrap();
    assert!(git.tags().await.unwrap().is_empty());
    git.restore_tag("v1", &id).await.unwrap();
    assert_eq!(git.tags().await.unwrap(), before);
    assert!(git.restore_tag("v1", &id).await.is_err(), "exists already");
    for name in ["-d", "a b", "x..y", ""] {
        let error = git.create_tag(&tag(name, false)).await.unwrap_err();
        assert_eq!(error.code, "git_bad_name", "{name}");
    }
}

#[tokio::test]
async fn turning_signing_on_signs_what_comes_next() {
    let signed = Signed::new().await;
    let repo = &signed.repo;
    let home = Home::isolated_in(signed.folder.path().join("home"));
    let workspace = Workspace::open(home).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    // Not left out: the settings of whoever runs the tests would show through.
    repo.git(&["config", "user.signingkey", "test@example.com"]);
    repo.git(&["config", "tag.gpgSign", "false"]);
    let before = workspace.signing(Some(&id)).await.unwrap();
    assert!(!before.sign_commits && !before.sign_tags);
    assert_eq!(
        before.key.as_deref(),
        Some(signed.key.as_str()),
        "by address"
    );

    let change = |key: &str| SigningChange {
        scope: ConfigScope::Project,
        key: key.to_owned(),
        sign_commits: true,
        sign_tags: true,
    };
    let error = workspace.save_signing(Some(&id), change("AB")).await;
    assert_eq!(error.unwrap_err().code, "unknown_key");
    let after = workspace
        .save_signing(Some(&id), change(&signed.key))
        .await
        .unwrap();
    assert!(after.ready && after.sign_commits && after.sign_tags && after.own_settings);
    repo.write("file.txt", "new\n");
    repo.commit("signed by default");
    let found = workspace.signatures(&id, &[repo.head()]).await.unwrap();
    assert_eq!(found[0].state, SignatureState::Good);
}

/// Answers by path and remembers the requests.
struct FakeGitHub {
    url: String,
    seen: Arc<Mutex<Vec<String>>>,
}

impl FakeGitHub {
    /// `permitted`: whether the token may manage keys.
    async fn start(permitted: bool, key_id: String) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = Arc::clone(&seen);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut data = Vec::new();
                let mut buffer = [0; 8192];
                while !complete(&data) {
                    match socket.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(count) => data.extend_from_slice(&buffer[..count]),
                    }
                }
                let request = String::from_utf8_lossy(&data).into_owned();
                let uploaded = log
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|old| old.starts_with("POST /user/gpg_keys"));
                let (status, body) = answer(&request, permitted, uploaded, &key_id);
                log.lock().unwrap().push(request);
                let scopes = if permitted {
                    "repo, write:gpg_key"
                } else {
                    "repo"
                };
                let text = body.to_string();
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\nx-oauth-scopes: {scopes}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    text.len()
                );
                let _ = socket.write_all(format!("{head}{text}").as_bytes()).await;
            }
        });
        FakeGitHub { url, seen }
    }

    fn count(&self, start: &str) -> usize {
        let seen = self.seen.lock().unwrap();
        seen.iter().filter(|text| text.starts_with(start)).count()
    }
}

fn complete(data: &[u8]) -> bool {
    let text = String::from_utf8_lossy(data).to_lowercase();
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .map_or(0, |length| length.trim().parse().unwrap());
    body.len() >= length
}

fn answer(request: &str, permitted: bool, uploaded: bool, key_id: &str) -> (u16, Value) {
    if !request.contains("authorization: Bearer good") {
        return (401, json!({ "message": "Bad credentials" }));
    }
    if request.starts_with("GET /user ") {
        return (200, json!({ "login": "ann" }));
    }
    if request.contains(" /user/gpg_keys") {
        if !permitted {
            return (404, json!({ "message": "Not Found" }));
        }
        let key = json!({
            "key_id": key_id,
            "emails": [{ "email": "test@example.com", "verified": true }],
        });
        return match uploaded || request.starts_with("POST") {
            true => (200, json!([key])),
            false => (200, json!([])),
        };
    }
    if request.starts_with("POST /graphql") {
        let commit = json!({ "signature": { "isValid": true, "state": "VALID" } });
        return (
            200,
            json!({ "data": { "repository": { "c0": commit, "c1": null } } }),
        );
    }
    (404, json!({ "message": "Not Found" }))
}

#[tokio::test]
async fn a_token_is_checked_before_it_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let github = FakeGitHub::start(false, String::new()).await;
    let workspace = Workspace::open(Home::isolated_in(folder.path()))
        .unwrap()
        .with_github(&github.url, None);
    assert!(workspace.github_state().await.unwrap().account.is_none());
    let error = workspace.save_github_token("bad").await.unwrap_err();
    assert_eq!(error.code, "github_token_rejected");
    assert!(workspace.github_state().await.unwrap().source.is_none());
    workspace.save_github_token("good").await.unwrap();
    let state = workspace.github_state().await.unwrap();
    let account = state.account.unwrap();
    assert_eq!(
        (account.login.as_str(), account.manages_keys),
        ("ann", Some(false))
    );
    assert!(!serde_json::to_string(&account).unwrap().contains("good"));
    let error = Arc::new(workspace).github_login().await;
    assert!(error.is_err(), "there is no gh");
}

#[tokio::test]
async fn signs_in_with_gh_and_finds_out_what_github_thinks() {
    let signed = Signed::new().await;
    let repo = &signed.repo;
    repo.git(&["commit", "-q", "-S", "--allow-empty", "-m", "signed"]);
    repo.git(&["remote", "add", "origin", "git@github.com:ann/demo.git"]);
    let github = FakeGitHub::start(true, signed.key[24..].to_owned()).await;

    // Shows a code and ends once the "user" is done.
    let folder = signed.folder.path();
    let (gh, done, asked) = (folder.join("gh"), folder.join("done"), folder.join("asked"));
    script(
        &gh,
        &format!(
            "case \"$1 $2\" in\n'auth token') [ -e '{0}' ] && echo good || exit 1 ;;\n\
             'auth login') echo '! First copy your one-time code: AB12-CD34' >&2\n\
             while [ ! -e '{0}' ]; do sleep 0.05; done ;;\n\
             'auth logout') echo \"$*\" >> '{1}'\n\
             case \"$*\" in *--user*) echo 'unknown flag: --user' >&2; exit 1 ;; esac\n\
             [ -e '{0}' ] && rm '{0}' || exit 1 ;;\nesac",
            done.display(),
            asked.display()
        ),
    );
    let workspace = Workspace::open(Home::isolated_in(folder.join("home")))
        .unwrap()
        .with_github(&github.url, Some(gh.to_str().unwrap()));
    let workspace = Arc::new(workspace);
    let id = workspace.add(&repo.path).await.unwrap().id;
    let objects = [repo.head(), repo.git(&["rev-parse", "HEAD~"])];
    let error = workspace.github_verdicts(&id, &objects).await.unwrap_err();
    assert_eq!(error.code, "github_signed_out");

    let code = workspace.github_login().await.unwrap();
    assert_eq!(code.code, "AB12-CD34");
    assert_eq!(workspace.github_state().await.unwrap().login, Some(code));
    std::fs::write(&done, "").unwrap();
    let state = loop {
        let state = workspace.github_state().await.unwrap();
        if state.login.is_none() {
            break state;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(state.source, Some(AccountSource::Gh));
    assert_eq!(state.login_error, None);

    // The unsigned commit is not asked about, and the answer is remembered.
    for _ in 0..2 {
        let verdicts = workspace.github_verdicts(&id, &objects).await.unwrap();
        assert_eq!(verdicts.len(), 1);
        assert!(verdicts[0].verified && verdicts[0].id == objects[0]);
    }
    assert_eq!(github.count("POST /graphql"), 1);

    // An older `gh` does not know the option with the account. Then without it.
    workspace.github_logout().await.unwrap();
    let state = workspace.github_state().await.unwrap();
    assert!(state.source.is_none() && state.account.is_none() && state.error.is_none());
    let asked = std::fs::read_to_string(&asked).unwrap();
    let asked: Vec<_> = asked.lines().collect();
    let plain = "auth logout --hostname github.com";
    assert_eq!(asked, [&format!("{plain} --user ann"), plain]);
    // The client that was kept for a minute is gone, too.
    let error = workspace.github_client().await.err().unwrap();
    assert_eq!(error.code, "github_signed_out");
    workspace.github_logout().await.unwrap();
}
