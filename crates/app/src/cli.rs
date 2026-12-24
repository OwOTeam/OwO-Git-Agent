//! What can be typed on the command line.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

const DEFAULT_PORT: u16 = 7421;

/// A local Git client with a sidebar, conflict help and AI support.
#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    #[command(flatten)]
    pub open: OpenOptions,
    /// Port on this computer.
    #[arg(long, global = true, env = "OWO_GIT_AGENT_PORT", default_value_t = DEFAULT_PORT)]
    pub port: u16,
}

#[derive(Subcommand)]
pub enum Command {
    /// Open the interface. This is the default.
    Open(OpenOptions),
    /// Run the service without opening anything, for example on a server.
    Serve,
    /// Print a new sign-in link for the running service.
    Link,
    /// Add the program to the menu of the system, for the current user.
    Install {
        /// Folder with the desktop window, as `desktop/` builds it.
        #[arg(long)]
        shell: Option<PathBuf>,
    },
    /// Remove the program from the menu. Settings and projects stay.
    Uninstall,
}

#[derive(Args)]
pub struct OpenOptions {
    /// Project to show. It is added to the list if it is new.
    pub path: Option<PathBuf>,
    /// Use a tab of the default browser instead of a separate window.
    #[arg(long)]
    pub browser: bool,
}
