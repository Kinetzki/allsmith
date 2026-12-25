//! The router while it runs.

use std::{
    io,
    os::windows::process::CommandExt,
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

use crate::{Stop, error_windows, job_object::JobObject};

/// How often somebody looks whether it has ended or has to end.
pub const PAUSE: Duration = Duration::from_millis(50);

/// Ends when it is dropped.
pub struct Process {
    child: Child,
    job: JobObject,
}

pub enum Ending {
    Exited(ExitStatus),
    Stopped,
    TooLate,
}

impl Process {
    /// Windows takes a process into a job only once it runs. If this program dies in that moment, the router goes on
    /// until its own time is over.
    pub fn start(command: &mut Command, cores: Option<usize>) -> io::Result<Self> {
        let job = JobObject::new(cores)?;
        command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        let child = error_windows::suppressed(|| command.spawn())?;
        // Made first, so that leaving early ends the process.
        let mut process = Self { child, job };
        // A program without one of its libraries has already ended here, and its exit code tells more than this error.
        if let Err(error) = process.job.add(&process.child)
            && process.child.try_wait()?.is_none()
        {
            return Err(error);
        }
        Ok(process)
    }

    #[cfg(test)]
    pub fn child(&self) -> &Child {
        &self.child
    }

    pub fn wait(&mut self, longest: Duration, stop: &Stop) -> io::Result<Ending> {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                return Ok(Ending::Exited(status));
            }
            if stop.is_set() {
                return Ok(Ending::Stopped);
            }
            if start.elapsed() > longest {
                return Ok(Ending::TooLate);
            }
            thread::sleep(PAUSE);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // The process itself too, in case it never got into the job.
        let ended = self.job.end().and(self.child.kill()).and_then(|()| self.child.wait());
        if let Err(error) = ended {
            tracing::warn!(%error, "the router could not be ended");
        }
    }
}
