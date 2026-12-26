//! Runs the conversation with the client from the first message until it leaves.

use std::{path::PathBuf, process::ExitCode, sync::Arc, time::Duration};

use allsmith_mcp_handler::McpHandler;
use rmcp::ServiceExt;
use tokio::{
    io::{duplex, stdin, stdout},
    runtime::Runtime,
    spawn,
    task::spawn_blocking,
    time::timeout,
};

use crate::{input, logging::RecentLog, project::ProjectLink};

/// How long a change that is being saved may take after the client has left.
const FINISH_TIME: Duration = Duration::from_secs(10);
const INPUT_BUFFER_BYTES: usize = 64 * 1024;

pub fn run(folder: PathBuf, log: Arc<RecentLog>) -> ExitCode {
    let runtime = match Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "the server could not start");
            return ExitCode::FAILURE;
        }
    };
    let ended = runtime.block_on(serve(folder, log));
    runtime.shutdown_timeout(FINISH_TIME);
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error, "the MCP connection failed");
            ExitCode::FAILURE
        }
    }
}

async fn serve(folder: PathBuf, log: Arc<RecentLog>) -> Result<(), String> {
    let link = Arc::new(ProjectLink::new(folder, log));
    let handler = McpHandler::new(link.clone());
    // Opening a large project takes a while. The handshake must not wait for it.
    let opening = Arc::clone(&link);
    spawn_blocking(move || {
        if let Err(error) = opening.open() {
            tracing::warn!(code = error.code, "no project session yet, the next tool call tries again");
        }
    });
    let (messages, forwarded) = duplex(INPUT_BUFFER_BYTES);
    spawn(async {
        if let Err(error) = input::forward(stdin(), forwarded).await {
            tracing::error!(%error, "the client's input cannot be read");
        }
    });
    let running = handler.serve((messages, stdout())).await.map_err(|error| error.to_string())?;
    let ended = running.waiting().await.map(drop).map_err(|error| error.to_string());
    match timeout(FINISH_TIME, spawn_blocking(move || link.finish())).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::error!(%error, "finishing the last work failed"),
        Err(_) => tracing::error!("the last work was not finished in time"),
    }
    ended
}
