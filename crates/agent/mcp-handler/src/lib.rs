//! Answers MCP requests with the tool catalog, whatever carries the messages.

mod replies;

use std::{collections::BTreeSet, sync::Arc};

use allsmith_agent_tools::{CancelFlag, GUIDE, ToolDispatcher, ToolError, tool_definitions};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, Implementation, ListToolsResult, PaginatedRequestParams,
        ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
};
use serde_json::Value;
use tokio::{select, task::spawn_blocking};

/// Cheap to clone, so that a transport without sessions can take one for each request.
#[derive(Clone)]
pub struct McpHandler {
    tools: Arc<dyn ToolDispatcher>,
    catalog: Arc<Catalog>,
}

struct Catalog {
    tools: Vec<Tool>,
    names: BTreeSet<String>,
}

/// Cancels a call that nobody waits for any more, also when the transport gives it up without a word.
struct Awaited(CancelFlag);

impl Drop for Awaited {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

impl McpHandler {
    pub fn new(tools: Arc<dyn ToolDispatcher>) -> Self {
        let offered: Vec<Tool> = tool_definitions().into_iter().map(replies::tool).collect();
        let names = offered.iter().map(|tool| tool.name.to_string()).collect();
        Self { tools, catalog: Arc::new(Catalog { tools: offered, names }) }
    }
}

impl ServerHandler for McpHandler {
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
        Ok(ListToolsResult::with_all_items(self.catalog.tools.clone()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let name = request.name.to_string();
        if !self.catalog.names.contains(&name) {
            return Err(ErrorData::invalid_params("there is no tool with this name", None));
        }
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let tools = Arc::clone(&self.tools);
        let cancel = CancelFlag::default();
        let awaited = Awaited(cancel.clone());
        let mut call = spawn_blocking(move || tools.dispatch_cancellable(&name, arguments, &cancel));
        let ended = select! {
            ended = &mut call => ended,
            () = context.ct.cancelled() => {
                awaited.0.cancel();
                call.await
            }
        };
        let outcome = ended.unwrap_or_else(|error| {
            tracing::error!(%error, "a tool call panicked");
            Err(ToolError {
                code: "INTERNAL".to_owned(),
                message: "The server hit an unexpected problem while it ran the tool.".to_owned(),
                details: Value::Null,
            })
        });
        Ok(replies::result(outcome).into())
    }
}
