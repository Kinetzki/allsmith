//! Finds the tool for a call, runs it on the open project, and logs how it went.

use std::{sync::Arc, time::Instant};

use allsmith_routing_jobs::RoutingJobs;
use allsmith_session::Session;
use allsmith_simulation_jobs::SimulationJobs;
use serde_json::{Map, Value};

use crate::{
    CancelFlag, ModelRenderer, ToolDefinition, ToolDispatcher, ToolError, ToolOutput, arguments, errors, registry,
    tool::{Action, Tool},
    workspace::Live,
};

pub struct AgentTools {
    session: Arc<Session>,
    jobs: Arc<RoutingJobs>,
    simulations: Arc<SimulationJobs>,
    renderer: Arc<dyn ModelRenderer>,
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
        Self { session, jobs, simulations, renderer, tools: registry::all() }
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

    pub(crate) fn all(&self) -> &[Tool] {
        &self.tools
    }

    fn run(&self, tool: &Tool, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        // Clients may leave the arguments of a tool without any out.
        let arguments = if arguments.is_null() { Value::Object(Map::new()) } else { arguments };
        arguments::check_size(&arguments)?;
        match &tool.action {
            Action::Design(run) => run(&mut Live(&self.session), arguments).map(|value| ToolOutput::Json { value }),
            Action::App(run) => run(self, cancel, arguments),
        }
    }
}

impl ToolDispatcher for AgentTools {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        let Some(tool) = self.tools.iter().find(|known| known.name == tool) else {
            return Err(errors::error("UNKNOWN_TOOL", "there is no tool with this name"));
        };
        let started = Instant::now();
        let outcome = self.run(tool, arguments, cancel);
        let code = outcome.as_ref().err().map_or("OK", |failure| failure.code.as_str());
        tracing::info!(tool = tool.name, code, duration_ms = started.elapsed().as_millis() as u64, "tool call");
        outcome
    }
}
