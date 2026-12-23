//! Opens the project in this process when no app has it open.

use std::{path::Path, sync::Arc};

use allsmith_agent_tools::{AgentTools, LazyRenderer, ToolError};
use allsmith_kernel_client::KernelClient;
use allsmith_project_store::{FolderRepository, StoreError};
use allsmith_session::{HostMode, Session, SessionDeps, while_opening};
use serde_json::Value;

const LOCKED: &str = "\
Another program has this project open. If it is the allsmith app, ask the user to switch on agent access in the app's \
settings, or to close the project there. If it is another AI agent, its session has to end first. Then call the tool \
again.";

pub fn open(folder: &Path) -> Result<AgentTools, ToolError> {
    let repository = FolderRepository::open(folder).map_err(|error| match error {
        StoreError::Locked => failure("PROJECT_LOCKED", LOCKED),
        error => while_opening(error).into(),
    })?;
    let kernel = KernelClient::beside_current_exe().map_err(|error| {
        tracing::error!(%error, "the geometry worker could not be located");
        failure("KERNEL_UNAVAILABLE", "The geometry engine is missing. Reinstall allsmith.")
    })?;
    let deps = SessionDeps { kernel: Arc::new(kernel), repository: Arc::new(repository) };
    let session = Session::open(deps, HostMode::Headless)?;
    Ok(AgentTools::new(Arc::new(session), Arc::new(LazyRenderer::default())))
}

pub fn failure(code: &str, message: &str) -> ToolError {
    ToolError { code: code.to_owned(), message: message.to_owned(), details: Value::Null }
}
