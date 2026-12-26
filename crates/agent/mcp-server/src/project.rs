//! Finds whoever has the project open.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use allsmith_agent_tools::{AgentTools, CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use allsmith_attach_channel::{AttachClient, AttachError};
use serde_json::Value;

use crate::{
    headless::{self, failure},
    logging::RecentLog,
};

/// Errors after which a session without the app can never save again: the files were changed, or
/// the project was taken over, by another program.
const SESSION_IS_OVER: [&str; 2] = ["EXTERNAL_CHANGE_CONFLICT", "PROJECT_LOCKED"];

pub struct ProjectLink {
    folder: PathBuf,
    log: Arc<RecentLog>,
    /// Held during a call, because nobody may still use a session when the project is opened anew.
    host: Mutex<Option<Host>>,
}

enum Host {
    /// Kept for good: an agent that lost the app must not silently go on with another copy of the
    /// project.
    App(AttachClient),
    Headless(AgentTools),
}

impl ProjectLink {
    pub fn new(folder: PathBuf, log: Arc<RecentLog>) -> Self {
        Self { folder, log, host: Mutex::new(None) }
    }

    /// Opens the project ahead of the first call, which would do so otherwise.
    pub fn open(&self) -> Result<(), ToolError> {
        self.found(&mut self.lock()).map(drop)
    }

    /// Waits for the call that is running, and keeps what the router has done by now. In the app, its work goes on.
    pub fn finish(&self) {
        if let Some(Host::Headless(tools)) = &*self.lock() {
            tools.finish();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Host>> {
        self.host.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn found<'a>(&self, host: &'a mut Option<Host>) -> Result<&'a Host, ToolError> {
        Ok(match host {
            Some(found) => found,
            none => none.insert(find(&self.folder, &self.log)?),
        })
    }
}

impl ToolDispatcher for ProjectLink {
    fn dispatch_cancellable(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Result<ToolOutput, ToolError> {
        let mut host = self.lock();
        if cancel.is_cancelled() {
            return Err(failure("CANCELLED", "The call was cancelled before it began. Nothing was changed."));
        }
        match self.found(&mut host)? {
            Host::App(app) => app.dispatch_cancellable(tool, arguments, cancel),
            Host::Headless(tools) => {
                let outcome = tools.dispatch_cancellable(tool, arguments, cancel);
                if outcome.as_ref().is_err_and(|error| SESSION_IS_OVER.contains(&error.code.as_str())) {
                    // Everything it holds is saved, so the next call opens the project anew.
                    *host = None;
                }
                outcome
            }
        }
    }
}

fn find(folder: &Path, log: &Arc<RecentLog>) -> Result<Host, ToolError> {
    match AttachClient::connect(folder) {
        Ok(app) => {
            tracing::info!("attached to the running app");
            Ok(Host::App(app))
        }
        Err(AttachError::NotListening) => {
            let tools = headless::open(folder, Arc::clone(log))?;
            tracing::info!("opened the project without the app");
            Ok(Host::Headless(tools))
        }
        Err(AttachError::Io(error)) => {
            tracing::error!(%error, "the running app could not be reached");
            Err(failure(
                "APP_UNREACHABLE",
                "The allsmith app has this project open but does not answer. Ask the user to check that the app and \
                 this MCP server come from the same version, then call the tool again.",
            ))
        }
    }
}
