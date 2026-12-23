use std::{
    path::Path,
    sync::Arc,
    thread::{self, JoinHandle},
    time::Duration,
};

use allsmith_agent_tools::ToolDispatcher;
use tokio::{net::windows::named_pipe::NamedPipeServer, runtime, sync::oneshot, task::JoinSet, time::sleep};

use crate::{
    AttachError, connection,
    pipe::{self, Instance},
    pipe_name,
};

const RETRY_DELAY: Duration = Duration::from_millis(200);
/// Windows closes a pipe only after the runtime has collected its cancelled reads and connects.
/// They are ready at once, so this is plenty. Without it a tool call that still runs would keep
/// the pipes open, because it keeps the runtime from cleaning up after itself.
const CLOSING_TIME: Duration = Duration::from_millis(50);

/// The app's side. Dropping it closes the pipe and every connection.
pub struct AttachServer {
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl AttachServer {
    pub fn start(project_folder: &Path, tools: Arc<dyn ToolDispatcher>) -> Result<Self, AttachError> {
        let name = pipe_name::for_project(project_folder)?;
        let runtime = runtime::Builder::new_current_thread().enable_io().enable_time().build()?;
        let first = {
            let _inside = runtime.enter();
            pipe::create(&name, Instance::First)?
        };
        let (stop, stopped) = oneshot::channel();
        let thread = thread::Builder::new().name("agent-access".to_owned()).spawn(move || {
            runtime.block_on(async {
                tokio::select! {
                    _ = stopped => {}
                    () = listen(&name, first, tools) => {}
                }
                sleep(CLOSING_TIME).await;
            });
            // Does not wait for a tool call that still runs. Nobody is there to read its reply.
            runtime.shutdown_background();
        })?;
        Ok(Self { stop: Some(stop), thread: Some(thread) })
    }
}

impl Drop for AttachServer {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the agent access thread panicked");
        }
    }
}

async fn listen(name: &str, mut waiting: NamedPipeServer, tools: Arc<dyn ToolDispatcher>) {
    let mut connections = JoinSet::new();
    loop {
        let connected = waiting.connect().await;
        let next = next_instance(name).await;
        let pipe = std::mem::replace(&mut waiting, next);
        match connected {
            Ok(()) => {
                connections.spawn(connection::serve(pipe, tools.clone()));
            }
            Err(error) => tracing::warn!(%error, "an agent could not connect"),
        }
        while connections.try_join_next().is_some() {}
    }
}

async fn next_instance(name: &str) -> NamedPipeServer {
    loop {
        match pipe::create(name, Instance::Further) {
            Ok(pipe) => return pipe,
            Err(error) => tracing::warn!(%error, "no further agent can connect yet"),
        }
        sleep(RETRY_DELAY).await;
    }
}
