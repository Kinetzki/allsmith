//! What agents can do in one open project, and its pipe.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolError, ToolOutput};
use allsmith_attach_channel::AttachServer;
use serde_json::Value;

use super::AppWindow;
use crate::project::OpenProject;

/// Makes the tools that work on a project.
pub type MakeTools = Box<dyn Fn(&OpenProject) -> Arc<dyn ToolDispatcher> + Send + Sync>;

/// What agents get to work with, besides the project.
pub struct AgentKit {
    pub make_tools: MakeTools,
    pub window: Arc<AppWindow>,
}

/// The way in for agents to one open project. Closed until started.
#[derive(Default)]
pub struct AgentChannel {
    state: Mutex<ChannelState>,
    calls_so_far: AtomicU64,
}

#[derive(Default)]
struct ChannelState {
    /// Missing while agents are kept out.
    tools: Option<Arc<dyn ToolDispatcher>>,
    /// Dropping it closes the pipe and its connections, which cancels what these are running.
    pipe: Option<AttachServer>,
    error: Option<String>,
    /// The calls that came from elsewhere. Their connections stay when the project is closed.
    running: BTreeMap<u64, CancelFlag>,
}

#[derive(Default)]
pub struct Pipe {
    pub is_open: bool,
    pub error: Option<String>,
}

/// Takes a call off the list, also when its tool panics.
struct Running<'a> {
    channel: &'a AgentChannel,
    number: u64,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.channel.lock().running.remove(&self.number);
    }
}

impl AgentChannel {
    /// Does nothing when agents are already let in.
    pub fn start(&self, make_tools: &MakeTools, project: &OpenProject) {
        let mut state = self.lock();
        if state.pipe.is_some() {
            return;
        }
        let tools = Arc::clone(state.tools.get_or_insert_with(|| make_tools(project)));
        (state.pipe, state.error) = match AttachServer::start(&project.folder, tools) {
            Ok(pipe) => (Some(pipe), None),
            Err(cause) => {
                tracing::error!(?cause, "the agent channel could not be opened");
                (None, Some("The connection for agents could not be opened.".to_owned()))
            }
        };
    }

    /// Cancels what agents are running and waits for the pipe to close, without keeping others from
    /// asking for the status.
    pub fn stop(&self) {
        let stopped = std::mem::take(&mut *self.lock());
        stopped.running.values().for_each(CancelFlag::cancel);
        drop(stopped);
    }

    pub fn pipe(&self) -> Pipe {
        let state = self.lock();
        Pipe { is_open: state.pipe.is_some(), error: state.error.clone() }
    }

    /// Runs a call that did not come through the pipe. Returns nothing when agents are kept out.
    pub fn call(&self, tool: &str, arguments: Value, cancel: &CancelFlag) -> Option<Result<ToolOutput, ToolError>> {
        let number = self.calls_so_far.fetch_add(1, Ordering::Relaxed);
        let tools = {
            let mut state = self.lock();
            let tools = Arc::clone(state.tools.as_ref()?);
            state.running.insert(number, cancel.clone());
            tools
        };
        let _running = Running { channel: self, number };
        Some(tools.dispatch_cancellable(tool, arguments, cancel))
    }

    fn lock(&self) -> MutexGuard<'_, ChannelState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
