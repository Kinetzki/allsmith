//! What the web view is told without asking.

use std::sync::Arc;

use allsmith_routing_jobs::RoutingReport;
use allsmith_session::SessionEvent;
use allsmith_simulation_jobs::SimulationReport;
use tauri::{AppHandle, Emitter, Runtime};

use crate::agent_access::AgentQuestion;

pub const SESSION: &str = "session";
pub const ROUTING: &str = "routing";
pub const SIMULATION: &str = "simulation";
pub const AGENT_ASKS: &str = "agent-asks";
pub const PROJECT_SWITCHED: &str = "project-switched";
pub const CLOSE_REQUESTED: &str = "close-requested";
/// The user has answered the app's own question and stays.
pub const CLOSE_CANCELLED: &str = "close-cancelled";

pub enum Event<'a> {
    Session(&'a SessionEvent),
    /// After each round of the router, and at the end of its job.
    Routing(&'a RoutingReport),
    /// At every step of each simulation, whoever started it.
    Simulation(&'a SimulationReport),
    /// The window answers with `agent_answer`.
    AgentAsks(&'a AgentQuestion),
    /// An agent has opened, reloaded or closed the project, or tried to.
    ProjectSwitched,
}

/// Receives events on the thread that caused them, so it must return quickly.
pub type Events = Arc<dyn Fn(Event<'_>) + Send + Sync>;

pub fn to_web_view<R: Runtime>(app: AppHandle<R>) -> Events {
    Arc::new(move |event| {
        let told = match event {
            Event::Session(event) => app.emit(SESSION, event),
            Event::Routing(report) => app.emit(ROUTING, report),
            Event::Simulation(report) => app.emit(SIMULATION, report),
            Event::AgentAsks(question) => app.emit(AGENT_ASKS, question),
            Event::ProjectSwitched => app.emit(PROJECT_SWITCHED, ()),
        };
        if let Err(cause) = told {
            tracing::error!(%cause, "an event did not reach the window");
        }
    })
}
