//! Ties processes to this program: when it ends, for whatever reason, Windows ends them too.

#![allow(unsafe_code)]

use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    process::Child,
    ptr,
};

use windows_sys::Win32::System::{
    JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_AFFINITY,
        JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOB_OBJECT_LIMIT_PRIORITY_CLASS, JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_BASIC_LIMIT_INFORMATION,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
        TerminateJobObject,
    },
    Threading::BELOW_NORMAL_PRIORITY_CLASS,
};

use crate::Limits;

/// Nobody else has its handle, so it is gone together with this program.
pub struct JobObject(OwnedHandle);

impl JobObject {
    /// What the user works with goes before its processes.
    pub fn new(limits: Limits) -> io::Result<Self> {
        let Limits { cores, memory, alone } = limits;
        // SAFETY: null stands for the usual security and for no name.
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle is new and nobody else closes it.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(handle) });
        let flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION
            | JOB_OBJECT_LIMIT_PRIORITY_CLASS
            | cores.map_or(0, |_| JOB_OBJECT_LIMIT_AFFINITY)
            | memory.map_or(0, |_| JOB_OBJECT_LIMIT_PROCESS_MEMORY)
            | if alone { JOB_OBJECT_LIMIT_ACTIVE_PROCESS } else { 0 };
        let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
            BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
                LimitFlags: flags,
                ActiveProcessLimit: 1,
                Affinity: cores.unwrap_or(0),
                PriorityClass: BELOW_NORMAL_PRIORITY_CLASS,
                ..Default::default()
            },
            ProcessMemoryLimit: memory.unwrap_or(0),
            ..Default::default()
        };
        let size = size_of_val(&limits) as u32;
        // SAFETY: the pointer leads to the structure that belongs to this kind of information, and the size is its own.
        succeeded(unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size,
            )
        })?;
        Ok(job)
    }

    pub fn add(&self, process: &Child) -> io::Result<()> {
        // SAFETY: both handles are open as long as their owners exist.
        succeeded(unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process.as_raw_handle()) })
    }

    /// Ends all of its processes.
    pub fn end(&self) -> io::Result<()> {
        // SAFETY: the handle is open as long as its owner exists.
        succeeded(unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) })
    }
}

fn succeeded(result: i32) -> io::Result<()> {
    if result == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
