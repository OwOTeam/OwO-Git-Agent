//! What can be typed on the command line.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::assets;
use crate::queue;
use crate::replace::Order;

const DEFAULT_PORT: u16 = 7421;

/// A local Git client with a sidebar, conflict help and AI support.
#[derive(Parser)]
#[command(version = assets::version(), about)]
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
    /// Give agents the tools of this program. They start this themselves.
    Mcp,
    /// Add the program to the menu of the system, for the current user. One
    /// that runs is started again as this version.
    Install {
        /// Folder with the desktop window, as `desktop/` builds it.
        #[arg(long)]
        shell: Option<PathBuf>,
        /// If the program runs, end it even though something is unfinished:
        /// tasks and terminals stop, text that is not saved is lost.
        #[arg(long)]
        force: bool,
    },
    /// Remove the program. If it runs, it ends first. Settings and projects stay.
    Uninstall {
        /// End it even though something is unfinished.
        #[arg(long)]
        force: bool,
    },
    /// Let heavy work such as builds and tests wait for its turn, so that only
    /// one runs at a time: `queue -- cargo test`. Works without the service.
    Queue(queue::Options),
    /// Look for secrets in what is staged. The Git hook calls this before a
    /// commit, if it is switched on for a project.
    CheckSecrets,
    /// Put another version in place of the installed one. The service calls
    /// this itself.
    #[command(hide = true)]
    Replace(Order),
}

#[derive(Args)]
pub struct OpenOptions {
    /// Project to show. It is added to the list if it is new.
    pub path: Option<PathBuf>,
    /// Use a tab of the default browser instead of a separate window.
    #[arg(long)]
    pub browser: bool,
    /// Stay next to the clock and show no window, as at the start of the system.
    #[arg(long)]
    pub in_tray: bool,
    /// Give a service that is just starting a moment, instead of starting one.
    #[arg(long, hide = true)]
    pub wait: bool,
}
