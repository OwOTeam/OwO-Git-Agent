//! Starts and stops the service in a fixed order.

use std::future::IntoFuture;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use owo_git_engine::workspace::Workspace;
use owo_git_engine::{EngineError, Result};
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio_util::task::TaskTracker;

use crate::access::Access;
use crate::api::{self, App};
use crate::update::Updater;

/// Longest wait for a commit or rebase that is still running.
const LAST_WORK: Duration = Duration::from_secs(60);
/// Longest wait for answers that are still being written. A change goes on
/// without anybody who waits for it.
const LAST_ANSWER: Duration = Duration::from_secs(10);

pub struct Server {
    listener: TcpListener,
    router: Router,
    stop: Arc<Notify>,
    work: TaskTracker,
    workspace: Arc<Workspace>,
    updater: Arc<Updater>,
}

impl Server {
    /// Listens on this computer only.
    pub async fn bind(port: u16, workspace: Arc<Workspace>, access: Arc<Access>) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .await
            .map_err(|error| EngineError::new("port_in_use", format!("{port}: {error}")))?;
        workspace.listens_at(format!("http://127.0.0.1:{port}"));
        // Everything else works without it.
        if let Err(error) = workspace.listen(port) {
            tracing::warn!(code = error.code, "agents outside are not heard");
        }
        if let Err(error) = workspace.open_gate(port) {
            tracing::warn!(code = error.code, "commands of agents outside are not held");
        }
        let app = App::new(Arc::clone(&workspace), access, port);
        Ok(Server {
            listener,
            stop: Arc::clone(&app.stop),
            work: app.work.clone(),
            updater: Arc::clone(&app.updater),
            workspace,
            router: api::router(app),
        })
    }

    pub fn updater(&self) -> Arc<Updater> {
        Arc::clone(&self.updater)
    }

    /// Returns after Ctrl+C, a termination signal or "Quit" in the interface.
    /// First no new requests are taken, then running changes are finished.
    pub async fn run(self) -> Result<()> {
        let stop = self.stop;
        let workspace = self.workspace;
        let stopping = Arc::new(Notify::new());
        let told = Arc::clone(&stopping);
        let agents = Arc::clone(&workspace);
        let serving = axum::serve(self.listener, self.router).with_graceful_shutdown(async move {
            let reason = tokio::select! {
                _ = tokio::signal::ctrl_c() => "ctrl_c",
                () = terminated() => "terminated",
                () = stop.notified() => "quit",
            };
            tracing::info!(reason, "stopping");
            workspace.stop_listening();
            workspace.close_gate();
            workspace.close_all_terminals();
            workspace.stop_all_tasks();
            workspace.drop_questions();
            workspace.close_requests();
            workspace.stop_looking_back();
            workspace.stop_counting_talks();
            told.notify_one();
        });
        tokio::select! {
            ended = serving.into_future() => ended?,
            () = agents.watch_reserves() => {},
            () = agents.watch_batches() => {},
            // An answer that is still on its way, or a window that reads slowly.
            () = async { stopping.notified().await; tokio::time::sleep(LAST_ANSWER).await } => {
                tracing::warn!("stopped although an answer was not finished");
            }
        }
        self.work.close();
        let unfinished = self.work.len();
        if unfinished > 0 {
            tracing::info!(unfinished, "waiting for changes to finish");
        }
        let all = async { tokio::join!(self.work.wait(), agents.tasks_have_ended()) };
        let finished = tokio::time::timeout(LAST_WORK, all).await;
        match finished {
            Ok(_) => tracing::info!("stopped"),
            Err(_) => tracing::error!("stopped although a change was still running"),
        }
        Ok(())
    }
}

#[cfg(unix)]
async fn terminated() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut signal) => {
            signal.recv().await;
        }
        Err(_) => std::future::pending().await,
    }
}

#[cfg(not(unix))]
async fn terminated() {
    std::future::pending().await
}
