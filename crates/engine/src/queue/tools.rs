//! Which versions of compilers and interpreters a result comes from.
//!
//! They can change without any change in the project: `rustup update` puts
//! another compiler behind the same `cargo`.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use owo_git_domain::queue::Who;
use tokio::process::Command;

use super::{Request, program};
use crate::git::Git;
use crate::hidden::hide;

/// They only print a line or two.
const LIMIT: Duration = Duration::from_secs(10);
/// More files than this are not looked through.
const MOST_FILES: usize = 200_000;

/// A tool, how it is asked, the files of projects that use it, and the
/// commands that do.
struct Tool {
    ask: &'static [&'static str],
    files: &'static [&'static str],
    commands: &'static [&'static str],
}

const TOOLS: [Tool; 9] = [
    Tool {
        ask: &["rustc", "-vV"],
        files: &["Cargo.toml"],
        commands: &["cargo"],
    },
    Tool {
        ask: &["node", "--version"],
        files: &["package.json"],
        commands: &[
            "npm",
            "npx",
            "pnpm",
            "yarn",
            "bun",
            "node",
            "jest",
            "vitest",
            "playwright",
        ],
    },
    Tool {
        ask: &["go", "version"],
        files: &["go.mod"],
        commands: &["go"],
    },
    Tool {
        ask: &["python3", "--version"],
        files: &["pyproject.toml", "setup.py", "requirements.txt"],
        commands: &["python", "python3", "pytest", "tox"],
    },
    Tool {
        ask: &["java", "-version"],
        files: &["pom.xml", "build.gradle", "build.gradle.kts"],
        commands: &["gradle", "gradlew", "mvn", "mvnw"],
    },
    Tool {
        ask: &["dotnet", "--version"],
        files: &["global.json", "Directory.Build.props"],
        commands: &["dotnet"],
    },
    Tool {
        ask: &["dart", "--version"],
        files: &["pubspec.yaml"],
        commands: &["dart", "flutter"],
    },
    Tool {
        ask: &["cc", "--version"],
        files: &["CMakeLists.txt", "configure.ac", "meson.build"],
        commands: &["ctest"],
    },
    Tool {
        ask: &["ruby", "--version"],
        files: &["Gemfile"],
        commands: &["rspec"],
    },
];

/// What the tools of a project say about themselves. A script can use all of
/// them, so the files count and not only the command. `None` if one of them
/// does not answer: then nobody knows whether it is the same.
pub(super) async fn versions(request: &Request) -> Option<String> {
    let (folder, words) = (request.folder.as_path(), &request.texts());
    let (files, more) = Git::new(folder).files("", MOST_FILES).await.ok()?;
    if more {
        return None;
    }
    let names = |path: &String, wanted: &[&str]| {
        let name = path.rsplit('/').next().unwrap_or_default();
        wanted.contains(&name)
    };
    let command = words.first().map(|word| stem(word)).unwrap_or_default();
    let mut all = String::new();
    for tool in &TOOLS {
        if tool.commands.contains(&command) || files.iter().any(|path| names(path, tool.files)) {
            let answer = answer(tool, folder, words).await?;
            // The check of a task runs in the shell of the user, which can have
            // tools that this program does not find.
            if answer.is_empty() && request.who == Who::Check {
                return None;
            }
            all.push_str(&answer);
        }
    }
    Some(all)
}

fn stem(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or_default();
    name.split('.').next().unwrap_or_default()
}

/// Empty if it is not there: whoever does not have it does not use it.
async fn answer(tool: &Tool, folder: &Path, words: &[String]) -> Option<String> {
    let (name, args) = tool.ask.split_first()?;
    let mut command = Command::new(program(name.as_ref()));
    hide(command.as_std_mut());
    // `cargo +nightly test`
    if *name == "rustc" {
        command.args(words.get(1).filter(|word| word.starts_with('+')));
    }
    command
        .args(args)
        .current_dir(folder)
        // A version that is not there is not worth a download now.
        .env("RUSTUP_AUTO_INSTALL", "0")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    match tokio::time::timeout(LIMIT, command.output()).await.ok()? {
        Ok(output) if output.status.success() => {
            // `java` writes to the other one.
            let said = [output.stdout, output.stderr].concat();
            Some(String::from_utf8_lossy(&said).into_owned())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        _ => None,
    }
}
