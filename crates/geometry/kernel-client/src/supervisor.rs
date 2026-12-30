use std::{io, time::Duration};

use allsmith_kernel_proto::{KernelError, KernelRequest, KernelResponse};
use windows_sys::Win32::Foundation::{STATUS_DLL_NOT_FOUND, STATUS_ENTRYPOINT_NOT_FOUND};

use crate::connection::{Connection, Failure, Launch};

const MAX_STARTS: u32 = 3;

/// Loading OCCT takes a moment, however short the timeout for requests is.
const MIN_START_TIME: Duration = Duration::from_secs(10);

/// Keeps one worker running. A worker that fails a request in any way is ended, and the next
/// request gets a new one. The failed request is not repeated: it may be what broke the worker.
pub struct Supervisor {
    launcher: Box<dyn Launch>,
    timeout: Duration,
    connection: Option<Connection>,
    has_started: bool,
    is_unavailable: bool,
}

impl Supervisor {
    pub fn new(launcher: Box<dyn Launch>, timeout: Duration) -> Self {
        Self { launcher, timeout, connection: None, has_started: false, is_unavailable: false }
    }

    pub fn call(&mut self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        let kind = kind(&request);
        // A worker that died between requests must not cost the next one its answer.
        if !self.connection.as_mut().is_some_and(Connection::is_open) {
            self.connection = None;
        }
        let mut connection = match self.connection.take() {
            Some(connection) => connection,
            None => self.start(kind)?,
        };
        match connection.call(request, self.timeout) {
            Ok(result) => {
                self.connection = Some(connection);
                result
            }
            Err(failure) => {
                tracing::error!(request = kind, %failure, "the geometry worker is stopped");
                Err(match failure {
                    Failure::TimedOut => KernelError::Timeout,
                    _ => KernelError::Crash,
                })
            }
        }
    }

    /// After three failed starts in a row, later requests try just once more each, so that a
    /// broken installation answers quickly and a repaired one works again.
    fn start(&mut self, kind: &str) -> Result<Connection, KernelError> {
        if self.has_started {
            tracing::warn!(request = kind, "restarting the geometry worker");
        }
        let attempts = if self.is_unavailable { 1 } else { MAX_STARTS };
        let mut reason = String::new();
        for _ in 0..attempts {
            match self.try_start() {
                Ok(connection) => {
                    (self.has_started, self.is_unavailable) = (true, false);
                    return Ok(connection);
                }
                Err(failure) => {
                    tracing::error!(request = kind, %failure, "the geometry worker does not start");
                    reason = advice(&failure);
                }
            }
        }
        self.is_unavailable = true;
        Err(KernelError::Unavailable { reason })
    }

    /// A process can start and still be unusable, for example without its libraries. Only an
    /// answer proves that it works.
    fn try_start(&mut self) -> Result<Connection, Failure> {
        let mut connection = Connection::open(self.launcher.as_mut())?;
        match connection.call(KernelRequest::Ping, self.timeout.max(MIN_START_TIME))? {
            Ok(KernelResponse::Pong) => Ok(connection),
            _ => Err(Failure::WrongAnswer),
        }
    }
}

/// Why a worker does not start, and what the user can do about it.
pub fn advice(failure: &Failure) -> String {
    match failure {
        Failure::Launch(error) if error.kind() == io::ErrorKind::NotFound => {
            "its program file is missing; reinstall allsmith".to_owned()
        }
        Failure::Launch(_) => format!("{failure}; allow it in your security software, or reinstall allsmith"),
        Failure::Ended(STATUS_DLL_NOT_FOUND | STATUS_ENTRYPOINT_NOT_FOUND) => {
            "a library is missing; install the Microsoft Visual C++ Redistributable (x64), \
             and reinstall allsmith if that does not help"
                .to_owned()
        }
        Failure::Ended(_) => format!("{failure}; restart the computer, and reinstall allsmith if that does not help"),
        Failure::TimedOut => "it does not answer in time; try again, or restart the computer".to_owned(),
        Failure::Broken(_) | Failure::WrongAnswer | Failure::ThreadEnded => {
            "its answer makes no sense; reinstall allsmith".to_owned()
        }
    }
}

fn kind(request: &KernelRequest) -> &'static str {
    match request {
        KernelRequest::Ping => "ping",
        KernelRequest::Build { .. } => "build",
        KernelRequest::LoadShape { .. } => "load shape",
        KernelRequest::Tessellate { .. } => "tessellate",
        KernelRequest::Topology { .. } => "topology",
        KernelRequest::Outline { .. } => "outline",
        KernelRequest::Borders { .. } => "borders",
        KernelRequest::Interference { .. } => "interference",
        KernelRequest::Measure { .. } => "measure",
        KernelRequest::ProjectView { .. } => "project view",
        KernelRequest::Sightings { .. } => "sightings",
        KernelRequest::Export { .. } => "export",
    }
}
