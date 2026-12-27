//! Opens the project in this process when no app has it open.

use std::{path::Path, sync::Arc};

use allsmith_agent_tools::{AgentTools, LazyRenderer, ToolError};
use allsmith_kernel_client::KernelClient;
use allsmith_part_library::{Folders, PartLibrary, Places};
use allsmith_project_store::{FolderRepository, StoreError};
use allsmith_router_client::RouterProgram;
use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::{HostMode, Session, SessionDeps, while_opening};
use allsmith_simulation_jobs::SimulationJobs;
use allsmith_simulator_client::SimulatorProgram;
use serde_json::Value;

use crate::{host::Server, logging::RecentLog};

const LOCKED: &str = "\
Another program has this project open. If it is the allsmith app, ask the user to switch on agent access in the app's \
settings, or to close the project there. If it is another AI agent, its session has to end first. Then call the tool \
again.";

pub fn open(folder: &Path, log: Arc<RecentLog>) -> Result<AgentTools, ToolError> {
    let repository = FolderRepository::open(folder).map_err(|error| match error {
        StoreError::Locked => failure("PROJECT_LOCKED", LOCKED),
        error => while_opening(error).into(),
    })?;
    let kernel = KernelClient::beside_current_exe().map_err(|error| {
        tracing::error!(%error, "the geometry worker could not be located");
        failure("KERNEL_UNAVAILABLE", "The geometry engine is missing. Reinstall allsmith.")
    })?;
    let places = Places::beside_current_exe(&Folders::chosen()).map_err(|error| {
        tracing::error!(%error, "the library could not be located");
        failure("LIBRARY_UNAVAILABLE", "The library of parts is missing. Reinstall allsmith.")
    })?;
    let router = RouterProgram::beside_current_exe().map_err(|error| {
        tracing::error!(%error, "the router could not be located");
        failure("ROUTER_UNAVAILABLE", "The router is missing. Reinstall allsmith.")
    })?;
    let simulator = SimulatorProgram::beside_current_exe().map_err(|error| {
        tracing::error!(%error, "the simulator could not be located");
        failure("SIMULATOR_UNAVAILABLE", "The simulator is missing. Reinstall allsmith.")
    })?;
    let library = Arc::new(PartLibrary::new(places));
    let deps = SessionDeps { kernel: Arc::new(kernel), repository: Arc::new(repository), library };
    let session = Arc::new(Session::open(deps, HostMode::Headless)?);
    let jobs = RoutingJobs::new(Arc::clone(&session), Arc::new(router), |_| {});
    let simulations = SimulationJobs::new(Arc::clone(&session), Arc::new(simulator), |_| {});
    let renderer = Arc::new(LazyRenderer::default());
    let host = Server { folder: folder.to_owned(), log };
    Ok(AgentTools::new(session, Arc::new(jobs), Arc::new(simulations), renderer).with_host(Arc::new(host)))
}

pub fn failure(code: &str, message: &str) -> ToolError {
    ToolError { code: code.to_owned(), message: message.to_owned(), details: Value::Null }
}
