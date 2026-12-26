//! The port of the app, which leads to whichever project is open.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use allsmith_agent_port::{AgentPort, Key, Limits, PortError};
use allsmith_agent_tools::{CancelFlag, ProjectDesk, ProjectTools, ToolDispatcher, ToolError, ToolOutput};
use allsmith_mcp_handler::McpHandler;
use allsmith_session::{ErrorCode, SessionError};
use serde_json::Value;

use super::{Connection, KeyFile, PortStatus};
use crate::{project::Projects, settings::PortChoice};

pub struct AppPort {
    projects: Arc<Projects>,
    desk: Arc<dyn ProjectDesk>,
    key: KeyFile,
    state: Mutex<PortState>,
}

#[derive(Default)]
struct PortState {
    open: Option<(AgentPort, Connection)>,
    error: Option<String>,
}

impl AppPort {
    pub fn new(projects: Arc<Projects>, desk: Arc<dyn ProjectDesk>, key: KeyFile) -> Self {
        Self { projects, desk, key, state: Mutex::default() }
    }

    /// Opens the port with this number, or closes it. One that is open there already stays as it is.
    pub fn apply(&self, number: Option<u16>) {
        let mut state = self.lock();
        if number.is_some() && state.number() == number {
            return;
        }
        // First, so that a port can be opened again under its own number.
        *state = PortState::default();
        if let Some(number) = number {
            *state = self.open(number, self.key.read_or_make());
        }
    }

    /// Locks out everyone who has the old key.
    pub fn renew_key(&self) -> Result<(), SessionError> {
        let key = self.key.replace().map_err(|cause| {
            tracing::error!(%cause, "a new key for agents could not be saved");
            SessionError::new(ErrorCode::SaveFailed, "a new key could not be saved, so the old one still counts")
        })?;
        let mut state = self.lock();
        if let Some(number) = state.number() {
            *state = PortState::default();
            *state = self.open(number, Ok(key));
        }
        Ok(())
    }

    pub fn status(&self, choice: PortChoice) -> PortStatus {
        let state = self.lock();
        PortStatus {
            enabled: choice.enabled,
            number: choice.number,
            error: state.error.clone(),
            connection: state.open.as_ref().map(|(_, connection)| connection.clone()),
        }
    }

    fn open(&self, number: u16, key: std::io::Result<Key>) -> PortState {
        let failed = |message| PortState { open: None, error: Some(message) };
        let key = match key {
            Ok(key) => key,
            Err(cause) => {
                tracing::error!(%cause, "the key for agents can be neither read nor saved");
                return failed("The key for agents can be neither read nor saved.".to_owned());
            }
        };
        let around = ProjectTools::new(Arc::clone(&self.desk));
        let handler = McpHandler::new(Arc::new(EveryProject { opened: Arc::clone(&self.projects), around }));
        match AgentPort::open(number, key.clone(), Limits::default(), handler) {
            Ok(port) => {
                let connection = Connection::new(&port.url(), &key);
                PortState { open: Some((port, connection)), error: None }
            }
            Err(PortError::Taken(number)) => failed(format!(
                "Another program uses port {number}, perhaps a second window of allsmith. Close it or choose another \
                 number."
            )),
            Err(PortError::Reserved(number)) => {
                failed(format!("Windows keeps port {number} for itself. Choose another number."))
            }
            Err(PortError::Io(cause)) => {
                tracing::error!(%cause, number, "the port for agents could not be opened");
                failed(format!("Port {number} could not be opened."))
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, PortState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PortState {
    fn number(&self) -> Option<u16> {
        self.open.as_ref().map(|(port, _)| port.number())
    }
}

/// Runs each call in the project that is open at that moment, except for those that lead to another one. Closing a
/// project waits for what still runs in it.
struct EveryProject {
    opened: Arc<Projects>,
    around: ProjectTools,
}

impl ToolDispatcher for EveryProject {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        if self.around.has(tool) {
            return self.around.dispatch_cancellable(tool, arguments, cancel);
        }
        let project = self.opened.current();
        project.and_then(|project| project.agents.call(tool, arguments, cancel)).unwrap_or_else(|| {
            Err(ToolError {
                code: "NO_PROJECT".to_owned(),
                message: "No project is open in allsmith. Open one of list_projects with open_project, or ask the \
                          user to open one, then call the tool again."
                    .to_owned(),
                details: Value::Null,
            })
        })
    }
}
