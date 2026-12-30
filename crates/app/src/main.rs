//! Entry point: reads the command line and wires the parts together.

mod access;
mod api;
mod ask_copy;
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
mod relay;
mod renew;
mod replace;
mod replay;
mod server;
mod trace;
mod update;
mod window;

use std::ffi::OsString;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::Parser;
use owo_git_engine::follow::answer_hook;
use owo_git_engine::hold::answer_hold;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use owo_git_engine::{EngineError, Result};

use access::Access;
use cli::{Cli, Command};
use client::Running;
use server::Server;

/// How long the service before this one may need to end. It closes its port first,
/// so whoever starts the next one cannot see that it still works on its files.
const LAST_ENDS_WITHIN: Duration = Duration::from_secs(12);

/// An agent calls the program at each of its steps and may wait for it. So this
/// comes before anything else is prepared, and is not among the commands.
fn main() -> ExitCode {
    let options: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let Some(status) = ask_copy::refuse(&options) {
        return status;
    }
    if !guard::is_called_git() && (answer_hook(&options) || answer_hold(&options)) {
        return ExitCode::SUCCESS;
    }
    run()
}

#[tokio::main]
async fn run() -> ExitCode {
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
        Some(Command::Open(options)) => launch::open(cli.port, &options).await,
        None => launch::open(cli.port, &cli.open).await,
        Some(Command::Link) => link(cli.port).await,
        Some(Command::Install { shell, force }) => {
            logging::to_console();
            renew::install(cli.port, shell.as_deref(), force).await
        }
        Some(Command::Uninstall { force }) => {
            logging::to_console();
            renew::uninstall(cli.port, force).await
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The starter for Windows looks for the first word.
            eprintln!("error: {}", in_words(&error));
            ExitCode::FAILURE
        }
    }
}

/// For people who do not use the interface, or do not see it.
fn in_words(error: &EngineError) -> String {
    let code = owo_git_domain::codes::find(error.code);
    let text = format!("{} ({})\n{}", code.message, code.full(), error.detail);
    text.trim_end().to_owned()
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
    let workspace = Arc::new(take_over(&home).await?);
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
    let forgetting = tokio::spawn(Arc::clone(&workspace).forget_regularly());
    let result = server.run().await;
    fetching.abort();
    updating.abort();
    looking_back.abort();
    forgetting.abort();
    if let Some(order) = updater.take_order() {
        // Writes the last lines, because this process may end here.
        drop(log);
        replace::hand_over(port, &order)?;
    }
    result
}

/// Opens the data as the only service. Nobody sees the console of a service that
/// was started in the background, so a failure is also in the log.
async fn take_over(home: &Home) -> Result<Workspace> {
    let started = Instant::now();
    loop {
        match Workspace::open_service(home.clone()) {
            Err(error)
                if error.code == "already_running" && started.elapsed() < LAST_ENDS_WITHIN =>
            {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(error) => {
                tracing::error!(code = error.code, "the service cannot start");
                return Err(error);
            }
            Ok(workspace) => return Ok(workspace),
        }
    }
}

async fn link(port: u16) -> Result<()> {
    logging::to_console();
    match client::find(port).await? {
        Running::Yes => {
            println!("{}", client::link(port, &Home::locate()?, None).await?);
            Ok(())
        }
        Running::No => Err(EngineError::new("not_running", port.to_string())),
    }
}
