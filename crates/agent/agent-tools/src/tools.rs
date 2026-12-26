//! Finds the tool for a call, runs it on the open project, and logs how it went.

use std::{sync::Arc, time::Instant};

use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::Session;
use allsmith_simulation_jobs::SimulationJobs;
use serde_json::{Map, Value};

use crate::{
    CancelFlag, Host, ModelRenderer, ToolDefinition, ToolDispatcher, ToolError, ToolOutput, arguments, errors,
    registry,
    tool::{Action, Tool},
    workspace::Live,
};

pub struct AgentTools {
    session: Arc<Session>,
    jobs: Arc<RoutingJobs>,
    simulations: Arc<SimulationJobs>,
    renderer: Arc<dyn ModelRenderer>,
    host: Option<Arc<dyn Host>>,
    tools: Vec<Tool>,
}

/// The catalog, for a server that has no project open yet.
pub fn tool_definitions() -> Vec<ToolDefinition> {
    registry::all().iter().map(Tool::definition).collect()
}

impl AgentTools {
    pub fn new(
        session: Arc<Session>,
        jobs: Arc<RoutingJobs>,
        simulations: Arc<SimulationJobs>,
        renderer: Arc<dyn ModelRenderer>,
    ) -> Self {
        Self { session, jobs, simulations, renderer, host: None, tools: registry::all() }
    }

    /// Without one, the tools for what is around the project are refused.
    pub fn with_host(mut self, host: Arc<dyn Host>) -> Self {
        self.host = Some(host);
        self
    }

    /// For a program that ends. The router's last finished round is kept (A145), simulations are given up.
    pub fn finish(&self) {
        self.simulations.finish();
        self.jobs.finish();
    }

    pub(crate) fn session(&self) -> &Session {
        &self.session
    }

    pub(crate) fn jobs(&self) -> &RoutingJobs {
        &self.jobs
    }

    pub(crate) fn simulations(&self) -> &SimulationJobs {
        &self.simulations
    }

    pub(crate) fn renderer(&self) -> &dyn ModelRenderer {
        &*self.renderer
    }

    pub(crate) fn host(&self) -> Result<&dyn Host, ToolError> {
        let missing = || errors::error("NOT_IN_APP", "The program that runs this project does not offer this.");
        self.host.as_deref().ok_or_else(missing)
    }

    pub(crate) fn all(&self) -> &[Tool] {
        &self.tools
    }

    fn run(&self, tool: &Tool, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        match &tool.action {
            Action::Design(run) => run(&mut Live(&self.session), arguments).map(|value| ToolOutput::Json { value }),
            Action::App(run) => run(self, cancel, arguments),
            Action::Projects(_) => Err(errors::error(
                "NOT_IN_APP",
                "This connection belongs to one project. Only programs that come in over the port of the app can open \
                 another. The user finds it in the settings.",
            )),
        }
    }
}

pub(crate) fn answer(
    tool: &str,
    arguments: Value,
    run: impl FnOnce(Value) -> Result<ToolOutput, ToolError>,
) -> Result<ToolOutput, ToolError> {
    let started = Instant::now();
    // Clients may leave the arguments of a tool without any out.
    let arguments = if arguments.is_null() { Value::Object(Map::new()) } else { arguments };
    let outcome = arguments::check_size(&arguments).and_then(|()| run(arguments));
    let code = outcome.as_ref().err().map_or("OK", |failure| failure.code.as_str());
    tracing::info!(tool, code, duration_ms = started.elapsed().as_millis() as u64, "tool call");
    outcome
}

impl ToolDispatcher for AgentTools {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        let Some(tool) = self.tools.iter().find(|known| known.name == tool) else {
            return Err(errors::unknown_tool());
        };
        answer(tool.name, arguments, |arguments| self.run(tool, arguments, cancel))
    }
}
