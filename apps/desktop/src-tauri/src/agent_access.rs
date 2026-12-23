//! Lets agents reach the open project, only while the user allows it.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use allsmith_session::Session;
use serde::Serialize;
use ts_rs::TS;

use crate::project::OpenProject;

/// Whatever keeps the agent channel open. Dropping it closes the channel and its connections.
pub type Listener = Box<dyn Send + Sync>;

/// Opens the agent channel for a project, or says why that is impossible.
pub type Listen = Box<dyn Fn(&Path, Arc<Session>) -> Result<Listener, String> + Send + Sync>;

/// What cmd, PowerShell or a POSIX shell still acts on between double quotes. PowerShell also
/// takes typographic quotes for the end of the string.
const ACTIVE_IN_QUOTES: [char; 8] = ['"', '$', '`', '%', '!', '\u{201c}', '\u{201d}', '\u{201e}'];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct AgentStatus {
    pub enabled: bool,
    /// Agents can reach the open project right now.
    pub listening: bool,
    pub error: Option<String>,
    /// Registers this project with Claude Code. Missing while no project is open, and when a
    /// terminal could run a part of the folder's name.
    pub setup_command: Option<String>,
}

/// The way in for agents to one open project. Closed until started.
#[derive(Default)]
pub struct AgentChannel {
    state: Mutex<ChannelState>,
}

#[derive(Default)]
struct ChannelState {
    listener: Option<Listener>,
    error: Option<String>,
}

impl AgentChannel {
    /// Does nothing when agents are already let in.
    pub fn start(&self, listen: &Listen, folder: &Path, session: Arc<Session>) {
        let mut state = self.lock();
        if state.listener.is_some() {
            return;
        }
        *state = match listen(folder, session) {
            Ok(listener) => ChannelState { listener: Some(listener), error: None },
            Err(cause) => ChannelState { listener: None, error: Some(cause) },
        };
    }

    /// Waits for the channel to close, without keeping others from asking for the status.
    pub fn stop(&self) {
        let stopped = std::mem::take(&mut *self.lock());
        drop(stopped);
    }

    fn lock(&self) -> MutexGuard<'_, ChannelState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn status(enabled: bool, project: Option<&OpenProject>) -> AgentStatus {
    let Some(project) = project else {
        return AgentStatus { enabled, listening: false, error: None, setup_command: None };
    };
    let state = project.agents.lock();
    AgentStatus {
        enabled,
        listening: state.listener.is_some(),
        error: state.error.clone(),
        setup_command: server_program().and_then(|server| setup_command(&server, &project.folder)),
    }
}

fn server_program() -> Option<PathBuf> {
    match std::env::current_exe() {
        Ok(exe) => Some(exe.with_file_name(format!("cad-mcp{}", std::env::consts::EXE_SUFFIX))),
        Err(cause) => {
            tracing::error!(%cause, "the app cannot find its own folder");
            None
        }
    }
}

/// The user pastes this into a terminal, so nothing in it may mean more than a name there.
pub fn setup_command(server: &Path, folder: &Path) -> Option<String> {
    let [server, folder] = [server.to_str()?, folder.to_str()?];
    let is_plain = |path: &str| !path.contains(ACTIVE_IN_QUOTES) && !path.ends_with('\\');
    (is_plain(server) && is_plain(folder))
        .then(|| format!(r#"claude mcp add allsmith -- "{server}" --project "{folder}""#))
}

pub mod commands {
    use std::sync::Arc;

    use allsmith_session::SessionError;
    use tauri::State;

    use super::AgentStatus;
    use crate::{background, state::Desktop};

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
}
