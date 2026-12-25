//! The MCP side: handshake, tool list and tool calls.

use std::{collections::BTreeSet, path::PathBuf, process::ExitCode, sync::Arc, time::Duration};

use allsmith_agent_tools::{CancelFlag, GUIDE, tool_definitions};
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, Implementation, ListToolsResult, PaginatedRequestParams,
        ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
};
use serde_json::Value;
use tokio::{
    io::{duplex, stdin, stdout},
    runtime::Runtime,
    select, spawn,
    task::spawn_blocking,
    time::timeout,
};

use crate::{headless::failure, input, project::ProjectLink, replies};

/// How long a change that is being saved may take after the client has left.
const FINISH_TIME: Duration = Duration::from_secs(10);
const INPUT_BUFFER_BYTES: usize = 64 * 1024;

struct McpServer {
    link: Arc<ProjectLink>,
    tools: Vec<Tool>,
    names: BTreeSet<String>,
}

pub fn run(folder: PathBuf) -> ExitCode {
    let runtime = match Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "the server could not start");
            return ExitCode::FAILURE;
        }
    };
    let ended = runtime.block_on(serve(folder));
    runtime.shutdown_timeout(FINISH_TIME);
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error, "the MCP connection failed");
            ExitCode::FAILURE
        }
    }
}

async fn serve(folder: PathBuf) -> Result<(), String> {
    let server = McpServer::new(folder);
    // Opening a large project takes a while. The handshake must not wait for it.
    let link = Arc::clone(&server.link);
    spawn_blocking(move || {
        if let Err(error) = link.open() {
            tracing::warn!(code = error.code, "no project session yet, the next tool call tries again");
        }
    });
    let (messages, forwarded) = duplex(INPUT_BUFFER_BYTES);
    spawn(async {
        if let Err(error) = input::forward(stdin(), forwarded).await {
            tracing::error!(%error, "the client's input cannot be read");
        }
    });
    let link = Arc::clone(&server.link);
    let running = server.serve((messages, stdout())).await.map_err(|error| error.to_string())?;
    let ended = running.waiting().await.map(drop).map_err(|error| error.to_string());
    match timeout(FINISH_TIME, spawn_blocking(move || link.finish())).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::error!(%error, "finishing the last work failed"),
        Err(_) => tracing::error!("the last work was not finished in time"),
    }
    ended
}

impl McpServer {
    fn new(folder: PathBuf) -> Self {
        let tools: Vec<Tool> = tool_definitions().into_iter().map(replies::tool).collect();
        let names = tools.iter().map(|tool| tool.name.to_string()).collect();
        Self { link: Arc::new(ProjectLink::new(folder)), tools, names }
    }
}

impl ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("allsmith", env!("CARGO_PKG_VERSION")))
            .with_instructions(GUIDE)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.tools.clone()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let name = request.name.to_string();
        if !self.names.contains(&name) {
            return Err(ErrorData::invalid_params("there is no tool with this name", None));
        }
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let link = Arc::clone(&self.link);
        let cancel = CancelFlag::default();
        let mut call = spawn_blocking({
            let cancel = cancel.clone();
            move || link.call(&name, arguments, &cancel)
        });
        let ended = select! {
            ended = &mut call => ended,
            () = context.ct.cancelled() => {
                cancel.cancel();
                call.await
            }
        };
        let outcome = ended.unwrap_or_else(|error| {
            tracing::error!(%error, "a tool call panicked");
            Err(failure("INTERNAL", "The server hit an unexpected problem while it ran the tool."))
        });
        Ok(replies::result(outcome).into())
    }
}
