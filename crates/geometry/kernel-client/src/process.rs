use std::{
    io::{self, BufRead, BufReader, Read},
    path::PathBuf,
    process::{Child, ChildStderr, Command, Stdio},
    thread,
};

use crate::connection::{Launch, Launched, Worker};

pub struct WorkerProgram {
    path: PathBuf,
}

impl WorkerProgram {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Launch for WorkerProgram {
    fn launch(&mut self) -> io::Result<Launched> {
        let mut command = Command::new(&self.path);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = spawn(&mut command)?;
        let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        // Made first, so that leaving early ends the process.
        let worker = Box::new(WorkerProcess(child));
        let (Some(input), Some(output), Some(log)) = pipes else {
            return Err(io::Error::other("the worker has no pipes"));
        };
        thread::Builder::new().name("kernel-worker-log".into()).spawn(move || forward_log(log))?;
        Ok(Launched { worker, input: Box::new(input), output: Box::new(BufReader::new(output)) })
    }
}

#[cfg(windows)]
fn spawn(command: &mut Command) -> io::Result<Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
    crate::error_windows::suppressed(|| command.spawn())
}

#[cfg(not(windows))]
fn spawn(command: &mut Command) -> io::Result<Child> {
    command.spawn()
}

/// Ends the worker when dropped. It keeps nothing on disk, so it can be stopped at any time.
struct WorkerProcess(Child);

impl Worker for WorkerProcess {
    fn is_running(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(None))
    }

    fn exit_code(&mut self) -> Option<i32> {
        self.0.try_wait().ok()??.code()
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        if let Err(error) = self.0.kill().and_then(|()| self.0.wait()) {
            tracing::warn!(%error, "the geometry worker could not be stopped");
        }
    }
}

/// Reads the log all the time, because a full pipe would stop the worker.
fn forward_log(log: ChildStderr) {
    // A line without an end must not grow without limit.
    const MAX_LINE: u64 = 4096;
    let mut log = BufReader::new(log);
    let mut line = Vec::new();
    loop {
        line.clear();
        match log.by_ref().take(MAX_LINE).read_until(b'\n', &mut line) {
            Ok(0) => return,
            Ok(_) => tracing::debug!(target: "kernel_worker", "{}", String::from_utf8_lossy(&line).trim_end()),
            Err(error) => {
                tracing::warn!(%error, "the geometry worker's log could not be read");
                return;
            }
        }
    }
}
