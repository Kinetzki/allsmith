//! Lets agents reach the open project, only while the user allows it.
//!
//! There are two ways in. Each open project has a pipe that `cad-mcp` finds by the project's folder. The app itself has
//! a port, if the user opens it, and what arrives there goes to whichever project is open. Only there can an agent
//! open another one.

mod channel;
mod host;
mod key;
mod picture;
mod port;
mod projects;
mod setup;
mod window;

use serde::Serialize;
use ts_rs::TS;

use crate::{project::OpenProject, settings::Settings};

pub use channel::{AgentChannel, AgentKit, MakeTools};
pub use host::AppHost;
pub use key::KeyFile;
pub use picture::of_window;
pub use port::AppPort;
pub use projects::AgentProjects;
pub use setup::{Connection, setup_command};
pub use window::{AgentQuestion, AppWindow, TakePicture, WindowAnswer, WindowQuestion};

/// Cannot be printed for a log, because it may hold the key.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct AgentStatus {
    pub enabled: bool,
    /// Agents can reach the open project over its pipe right now.
    pub listening: bool,
    pub error: Option<String>,
    /// Registers this project with Claude Code. Missing while no project is open, and when a
    /// terminal could run a part of the folder's name.
    pub setup_command: Option<String>,
    pub port: PortStatus,
}

#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct PortStatus {
    /// What the user has chosen. While agents are kept out, the port is closed all the same.
    pub enabled: bool,
    pub number: u16,
    pub error: Option<String>,
    /// Missing while the port is closed.
    pub connection: Option<Connection>,
}

pub fn status(settings: &Settings, project: Option<&OpenProject>, port: &AppPort) -> AgentStatus {
    let pipe = project.map(|project| project.agents.pipe()).unwrap_or_default();
    AgentStatus {
        enabled: settings.agent_access,
        listening: pipe.is_open,
        error: pipe.error,
        setup_command: project.and_then(|project| setup::command_for(&project.folder)),
        port: port.status(settings.agent_port),
    }
}

pub mod commands {
    use std::sync::Arc;

    use allsmith_session::SessionError;
    use tauri::State;

    use super::{AgentStatus, AppWindow, WindowAnswer};
    use crate::{background, state::Desktop};

    #[tauri::command]
    pub fn agent_answer(window: State<'_, Arc<AppWindow>>, number: u64, answer: WindowAnswer) {
        window.answer(number, answer);
    }

    #[tauri::command]
    pub async fn agent_status(desktop: State<'_, Arc<Desktop>>) -> Result<AgentStatus, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || Ok(desktop.agent_status())).await
    }

    #[tauri::command]
    pub async fn agent_set_enabled(
        desktop: State<'_, Arc<Desktop>>,
        enabled: bool,
    ) -> Result<AgentStatus, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.set_agent_access(enabled)).await
    }

    #[tauri::command]
    pub async fn agent_set_port_enabled(
        desktop: State<'_, Arc<Desktop>>,
        enabled: bool,
    ) -> Result<AgentStatus, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.set_agent_port(enabled)).await
    }

    #[tauri::command]
    pub async fn agent_set_port_number(
        desktop: State<'_, Arc<Desktop>>,
        number: u32,
    ) -> Result<AgentStatus, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.set_agent_port_number(number)).await
    }

    #[tauri::command]
    pub async fn agent_renew_key(desktop: State<'_, Arc<Desktop>>) -> Result<AgentStatus, SessionError> {
        let desktop = Arc::clone(&desktop);
        background::run(move || desktop.renew_agent_key()).await
    }
}
