//! `owo-git-agent check-secrets`: what the Git hook runs before a commit from a
//! terminal or an agent. Prints where something was found, never what.

use std::process::ExitCode;

use owo_git_domain::secrets::Kind;
use owo_git_engine::Result;
use owo_git_engine::git::Git;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Finding, Workspace};

pub async fn run() -> ExitCode {
    match look().await {
        Ok(findings) if findings.is_empty() => ExitCode::SUCCESS,
        Ok(findings) => {
            eprintln!(
                "OwO! Git Agent stopped this commit. It looks as if there are secrets in it:"
            );
            for finding in &findings {
                eprintln!("  {}", describe(finding));
            }
            eprintln!("Take them out, or decide about them in OwO! Git Agent.");
            ExitCode::FAILURE
        }
        // Not a reason to keep anybody from working, but it has to be said.
        Err(error) => {
            let code = owo_git_domain::codes::find(error.code);
            eprintln!(
                "OwO! Git Agent could not look for secrets in this commit: {}",
                code.message
            );
            ExitCode::SUCCESS
        }
    }
}

async fn look() -> Result<Vec<Finding>> {
    let workspace = Workspace::open(Home::locate()?)?;
    let git = Git::new(std::env::current_dir()?);
    let root = git.root().await?;
    // `git commit -a` puts together the commit somewhere else than usual.
    let index = std::env::var_os("GIT_INDEX_FILE").map(|file| root.join(file));
    workspace.secrets_in_index(&root, index.as_deref()).await
}

fn describe(finding: &Finding) -> String {
    let place = match finding.line {
        Some(line) => format!("{}:{line}", finding.path),
        None => finding.path.clone(),
    };
    let what = match (finding.service, finding.kind) {
        (Some(service), _) => format!("key for {service}"),
        (_, Kind::PrivateKey) => "private key".to_owned(),
        (_, Kind::Address) => "address with a password".to_owned(),
        (_, Kind::Login) => "sign-in token".to_owned(),
        (_, Kind::File) => "file that is not meant for a repository".to_owned(),
        (_, Kind::Key | Kind::Password | Kind::Random) => "password or key".to_owned(),
    };
    format!("{place}  {what}  {}", finding.hint)
        .trim_end()
        .to_owned()
}
