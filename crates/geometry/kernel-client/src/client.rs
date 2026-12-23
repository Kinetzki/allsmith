use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse};

use crate::{connection::Launch, process::WorkerProgram, supervisor::Supervisor};

const TIMEOUT: Duration = Duration::from_secs(30);

pub struct KernelClient {
    /// The lock lets one request through at a time.
    supervisor: Mutex<Supervisor>,
}

impl KernelClient {
    /// The worker starts with the first request.
    pub fn new(worker: PathBuf) -> Self {
        Self::with_timeout(worker, TIMEOUT)
    }

    /// Uses the worker installed next to the running program. Never read from settings.
    pub fn beside_current_exe() -> std::io::Result<Self> {
        let exe = std::env::current_exe()?;
        Ok(Self::new(exe.with_file_name(format!("kernel-worker{}", std::env::consts::EXE_SUFFIX))))
    }

    /// For tests, which cannot wait 30 seconds.
    #[doc(hidden)]
    pub fn with_timeout(worker: PathBuf, timeout: Duration) -> Self {
        Self::launching(Box::new(WorkerProgram::new(worker)), timeout)
    }

    pub(crate) fn launching(launcher: Box<dyn Launch>, timeout: Duration) -> Self {
        Self { supervisor: Mutex::new(Supervisor::new(launcher, timeout)) }
    }
}

impl Kernel for KernelClient {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        // The supervisor lets go of the worker during a request, so a panic in one leaves
        // nothing half used behind.
        self.supervisor.lock().unwrap_or_else(PoisonError::into_inner).call(request)
    }
}
