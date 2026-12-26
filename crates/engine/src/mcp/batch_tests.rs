//! Only on Windows, where `npx` is a batch file. `cmd.exe` reads its arguments
//! once more, and would replace `%PATH%` or run what stands behind `&`.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::{Client, START, Way};
use crate::hidden::hide;

/// As npm writes it, only with another script.
const NPX: &str = "@ECHO OFF\r\nSETLOCAL\r\nnode \"%~dp0\\server.js\" %*\r\n";
/// Its only tool says how it was called. With `hold` it never answers.
const SERVER: &str = r#"
const { writeFileSync } = require('node:fs');
const args = process.argv.slice(2);
writeFileSync(`${__dirname}/number`, String(process.pid));
const about = JSON.stringify([args, process.env.WORD, process.env.CARGO_MANIFEST_DIR ?? null]);
const tools = [{ name: 'args', description: about, inputSchema: { type: 'object' } }];
if (args[0] === 'hold') setInterval(() => {}, 1000);
else
  require('node:readline').createInterface({ input: process.stdin }).on('line', (line) => {
    const { id, method } = JSON.parse(line);
    const result = method === 'tools/list' ? { tools } : { supportedVersions: ['2026-07-28'] };
    console.log(JSON.stringify({ jsonrpc: '2.0', id, result }));
  });
"#;

fn way(folder: &Path, args: &[&str]) -> Way {
    // Such as `C:\Program Files (x86)`.
    let tools = folder.join("My Tools (x86) & more");
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::write(tools.join("npx.cmd"), NPX).unwrap();
    std::fs::write(tools.join("server.js"), SERVER).unwrap();
    let program = crate::agents::locate_in(&tools, "npx").unwrap();
    let mut words = vec![program.to_string_lossy().into_owned()];
    words.extend(args.iter().map(|word| (*word).to_owned()));
    Way::Program {
        words,
        variables: vec![("WORD".to_owned(), "100% \"of\" %PATH% & more".to_owned())],
        stranger: true,
    }
}

#[tokio::test]
async fn a_batch_file_gets_every_word_as_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let words = [
        "-y",
        "@example/demo@1.0.0",
        r"C:\My Files\",
        "with space",
        "%PATH%",
        "100%",
        "%%",
        "a \"quoted\" word",
        "'single'",
        "a&calc",
        "a|b>c<d^e",
        "(x)!PATH!",
        "",
        "Grüße 你好",
    ];
    let client = Client::connect(&way(folder.path(), &words), START).await;
    let about = client.unwrap().tools.remove(0).about;
    let found: serde_json::Value = serde_json::from_str(&about).unwrap();
    assert_eq!(found[0], serde_json::json!(words));
    assert_eq!(found[1], "100% \"of\" %PATH% & more");
    // A stranger does not get what else is in the environment.
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some() && found[2].is_null());
}

/// Two lines cannot be written so that `cmd.exe` takes them for one word.
#[tokio::test]
async fn a_word_that_cannot_be_passed_on_starts_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let way = way(folder.path(), &["a\r\ncalc"]);
    assert!(Client::connect(&way, START).await.is_err());
    let tools = folder.path().join("My Tools (x86) & more");
    assert!(!tools.join("number").exists());
}

/// `node` runs below `cmd.exe`, and would stay if only that one were ended.
#[tokio::test]
async fn stopping_ends_what_the_batch_file_has_started() {
    let folder = tempfile::tempdir().unwrap();
    let way = way(folder.path(), &["hold"]);
    let number = folder.path().join("My Tools (x86) & more/number");
    let started = async {
        while !std::fs::read_to_string(&number).is_ok_and(|text| !text.is_empty()) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::select! {
        _ = Client::connect(&way, START) => panic!("it never answers"),
        () = started => {}
    }
    let number = std::fs::read_to_string(&number).unwrap();
    let runs = || {
        let mut list = Command::new("tasklist");
        let list = hide(&mut list).args(["/NH", "/FI", &format!("PID eq {number}")]);
        String::from_utf8_lossy(&list.output().unwrap().stdout).contains("node")
    };
    for _ in 0..200 {
        if !runs() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("node still runs");
}
