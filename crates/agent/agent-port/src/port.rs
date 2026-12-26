use std::{
    convert::Infallible,
    net::{Ipv4Addr, TcpListener as StdListener},
    sync::Arc,
    thread::{self, JoinHandle},
    time::Duration,
};

use hyper::{server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use rmcp::ServerHandler;
use tokio::{
    net::{TcpListener, TcpStream},
    runtime, select,
    sync::oneshot,
    task::{JoinError, JoinSet},
    time::sleep,
};

use crate::{Key, PortError, access::PATH, door::Door};

const RETRY_DELAY: Duration = Duration::from_millis(200);

/// What the programs on the port may take up.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Further ones wait until one of these is closed.
    pub connections: usize,
    /// How long a program may keep the port waiting for the rest of a request, or for the next one.
    pub silence: Duration,
    pub request_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { connections: 64, silence: Duration::from_secs(60), request_bytes: 32 * 1024 * 1024 }
    }
}

/// An open port. Dropping it closes the port and every connection, and cancels the calls that run.
pub struct AgentPort {
    number: u16,
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl AgentPort {
    /// Each request gets a clone of `server`. For number 0, Windows chooses one that is free.
    pub fn open<S: ServerHandler + Clone>(number: u16, key: Key, limits: Limits, server: S) -> Result<Self, PortError> {
        let bound = StdListener::bind((Ipv4Addr::LOCALHOST, number));
        let listener = bound.map_err(|error| PortError::on_opening(number, error))?;
        listener.set_nonblocking(true)?;
        let number = listener.local_addr()?.port();
        let runtime = runtime::Builder::new_current_thread().enable_io().enable_time().build()?;
        let listener = {
            let _inside = runtime.enter();
            TcpListener::from_std(listener)?
        };
        let door = Arc::new(Door::new(number, key, limits, server));
        let (stop, stopped) = oneshot::channel();
        let thread = thread::Builder::new().name("agent-port".to_owned()).spawn(move || {
            runtime.block_on(async {
                select! {
                    _ = stopped => {}
                    () = listen(listener, door, limits) => {}
                }
            });
            // Does not wait for a tool that still runs. It learns that nobody waits for its answer any more.
            runtime.shutdown_background();
        })?;
        tracing::info!(number, "the port for agents is open");
        Ok(Self { number, stop: Some(stop), thread: Some(thread) })
    }

    pub fn number(&self) -> u16 {
        self.number
    }

    pub fn url(&self) -> String {
        format!("http://{}:{}{PATH}", Ipv4Addr::LOCALHOST, self.number)
    }
}

impl Drop for AgentPort {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the thread of the port for agents panicked");
        }
        tracing::info!(number = self.number, "the port for agents is closed");
    }
}

async fn listen<S: ServerHandler + Clone>(listener: TcpListener, door: Arc<Door<S>>, limits: Limits) {
    let mut connections = JoinSet::new();
    loop {
        while let Some(ended) = connections.try_join_next() {
            note(ended);
        }
        if connections.len() >= limits.connections {
            connections.join_next().await.into_iter().for_each(note);
            continue;
        }
        match listener.accept().await {
            Ok((stream, _)) => {
                connections.spawn(serve(stream, Arc::clone(&door), limits));
            }
            Err(error) => {
                tracing::warn!(%error, "an agent could not connect");
                sleep(RETRY_DELAY).await;
            }
        }
    }
}

fn note(ended: Result<(), JoinError>) {
    if let Err(error) = ended {
        tracing::error!(%error, "a connection to an agent failed unexpectedly");
    }
}

async fn serve<S: ServerHandler + Clone>(stream: TcpStream, door: Arc<Door<S>>, limits: Limits) {
    let service = service_fn(|request| async { Ok::<_, Infallible>(door.answer(request).await) });
    let mut http = http1::Builder::new();
    http.timer(TokioTimer::new()).header_read_timeout(limits.silence);
    if let Err(error) = http.serve_connection(TokioIo::new(stream), service).await {
        tracing::debug!(%error, "a connection to an agent ended early");
    }
}
