//! Entry point: reads the command line and wires the parts together.

mod access;
mod api;
mod assets;
mod bridge;
mod check;
mod cli;
mod client;
mod desktop;
mod guard;
mod install;
mod launch;
mod logging;
mod queue;
mod renew;
mod replace;
mod replay;
mod server;
mod trace;
mod update;
mod window;

use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use owo_git_engine::{EngineError, Result};

use access::Access;
use cli::{Cli, Command};
use client::Running;
use server::Server;

#[tokio::main]
async fn main() -> ExitCode {
    if guard::is_called_git() {
        return guard::run().await;
    }
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::CheckSecrets) => return check::run().await,
        // The command may have changed the terminal or left something behind,
        // and its number can be larger than an `ExitCode` holds on Windows.
        Some(Command::Queue(options)) => {
            logging::to_console();
            match queue::run(options).await {
                Ok(code) => std::process::exit(code),
                Err(error) => Err(error),
            }
        }
        Some(Command::Serve) => serve(cli.port).await,
        Some(Command::Replace(order)) => replace::run(cli.port, &order).await,
        // Its output belongs to the agent, so nothing else may be printed.
        Some(Command::Mcp) => bridge::carry(cli.port).await,
        other => {
            logging::to_console();
            run(other, cli.open, cli.port).await
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let code = owo_git_domain::codes::find(error.code);
            eprintln!("error: {} ({})", code.message, code.full());
            if !error.detail.is_empty() {
                eprintln!("{}", error.detail);
            }
            ExitCode::FAILURE
        }
    }
}

async fn run(command: Option<Command>, default: cli::OpenOptions, port: u16) -> Result<()> {
    let options = match command {
        Some(Command::Link) => return link(port).await,
        Some(Command::Install { shell, force }) => {
            return renew::install(port, shell.as_deref(), force).await;
        }
        Some(Command::Uninstall { force }) => return renew::uninstall(port, force).await,
        Some(Command::Open(options)) => options,
        Some(
            Command::Serve
            | Command::Replace(_)
            | Command::Mcp
            | Command::CheckSecrets
            | Command::Queue(_),
        )
        | None => default,
    };
    launch::open(port, &options).await
}

/// Starts up in stages. A stage that fails ends the program before the next
/// one, and what was started is released in reverse order.
async fn serve(port: u16) -> Result<()> {
    let home = Home::locate()?;
    let log = logging::to_console_and_file(&logging::folder(&home))?;
    if matches!(client::find(port).await?, Running::Yes) {
        return Err(EngineError::new("already_running", port.to_string()));
    }
    let git = owo_git_engine::git::git_version().await?;
    let workspace = Arc::new(Workspace::open(home.clone())?);
    let access = Arc::new(Access::load(&home)?);
    match guard::install(&home.data) {
        Ok(folder) => workspace.guards_git_with(folder),
        // Tasks still work, only without previews of Git.
        Err(error) => tracing::error!(%error, "no previews for agents"),
    }
    let server = Server::bind(port, Arc::clone(&workspace), Arc::clone(&access)).await?;
    tracing::info!(
        version = assets::version(),
        port,
        git,
        config = %home.config.display(),
        data = %home.data.display(),
        projects = workspace.repos().len(),
        fetch_minutes = workspace.settings().fetch_minutes,
        "ready"
    );
    println!(
        "Open this link within 10 minutes (it works once):\n{}",
        access.link(port, None)?
    );
    let updater = server.updater();
    let fetching = tokio::spawn(Arc::clone(&workspace).fetch_regularly());
    let updating = tokio::spawn(Arc::clone(&updater).look_regularly());
    let looking_back = tokio::spawn(Arc::clone(&workspace).look_back_regularly());
    let result = server.run().await;
    fetching.abort();
    updating.abort();
    looking_back.abort();
    if let Some(order) = updater.take_order() {
        // Writes the last lines, because this process may end here.
        drop(log);
        replace::hand_over(port, &order)?;
    }
    result
}

async fn link(port: u16) -> Result<()> {
    match client::find(port).await? {
        Running::Yes => {
            println!("{}", client::link(port, &Home::locate()?, None).await?);
            Ok(())
        }
        Running::No => Err(EngineError::new("not_running", port.to_string())),
    }
}
