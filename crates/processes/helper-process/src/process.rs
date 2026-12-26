//! A helper program while it runs.

use std::{
    io,
    os::windows::process::CommandExt,
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CREATE_SUSPENDED};

use crate::{Stop, error_windows, job_object::JobObject, paused};

/// How often somebody looks whether it has ended or has to end.
pub(crate) const PAUSE: Duration = Duration::from_millis(50);

/// What a helper may use, besides its low priority.
#[derive(Debug, Clone, Copy, Default)]
pub struct Limits {
    /// Each core as a bit. All of them when left out.
    pub cores: Option<usize>,
    /// In bytes. The helper gets no more than this.
    pub memory: Option<usize>,
    /// Keeps it from starting other programs.
    pub alone: bool,
}

/// Ends when it is dropped.
pub struct Process {
    child: Child,
    job: JobObject,
}

/// Unless it is `Exited`, the helper may still run until its `Process` is dropped.
#[derive(Debug)]
pub enum Ending {
    Exited(ExitStatus),
    Stopped,
    TooLate,
    /// It wanted more memory than its limit.
    OutOfMemory,
}

impl Process {
    /// The limits count from its first instruction, because it is paused until it has them.
    pub fn start(command: &mut Command, limits: Limits) -> io::Result<Self> {
        let job = JobObject::new(limits)?;
        command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS | CREATE_SUSPENDED);
        let child = error_windows::suppressed(|| command.spawn())?;
        // Made first, so that leaving early ends the process.
        let process = Self { child, job };
        process.job.add(&process.child)?;
        paused::wake(process.child.id())?;
        Ok(process)
    }

    pub fn child(&self) -> &Child {
        &self.child
    }

    pub fn wait(&mut self, longest: Duration, stop: &Stop) -> io::Result<Ending> {
        let start = Instant::now();
        loop {
            let exited = self.child.try_wait()?;
            // Asked afterwards, because most programs end when they get no more memory.
            if self.job.has_reached_its_memory()? {
                return Ok(Ending::OutOfMemory);
            }
            if let Some(status) = exited {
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
            tracing::warn!(%error, "a helper program could not be ended");
        }
    }
}
