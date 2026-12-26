//! Ties processes to this program: when it ends, for whatever reason, Windows ends them too.

#![allow(unsafe_code)]

use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    process::Child,
    ptr,
};

use windows_sys::Win32::{
    Foundation::{INVALID_HANDLE_VALUE, WAIT_TIMEOUT},
    System::{
        IO::{CreateIoCompletionPort, GetQueuedCompletionStatus},
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_AFFINITY,
            JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOB_OBJECT_LIMIT_PRIORITY_CLASS, JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_ASSOCIATE_COMPLETION_PORT,
            JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECTINFOCLASS,
            JobObjectAssociateCompletionPortInformation, JobObjectExtendedLimitInformation, SetInformationJobObject,
            TerminateJobObject,
        },
        SystemServices::JOB_OBJECT_MSG_PROCESS_MEMORY_LIMIT,
        Threading::BELOW_NORMAL_PRIORITY_CLASS,
    },
};

use crate::Limits;

/// Nobody else has its handle, so it is gone together with this program.
pub struct JobObject {
    handle: OwnedHandle,
    /// Where Windows says that a limit was reached. Only there when memory is limited.
    messages: Option<OwnedHandle>,
}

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
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let mut job = Self { handle, messages: None };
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
        // SAFETY: the structure is the one of this kind of information.
        unsafe { job.set(JobObjectExtendedLimitInformation, &limits) }?;
        if memory.is_some() {
            let messages = new_port()?;
            let port =
                JOBOBJECT_ASSOCIATE_COMPLETION_PORT { CompletionPort: messages.as_raw_handle(), ..Default::default() };
            // SAFETY: as above.
            unsafe { job.set(JobObjectAssociateCompletionPortInformation, &port) }?;
            job.messages = Some(messages);
        }
        Ok(job)
    }

    /// # Safety
    /// `T` has to be the structure that belongs to this kind of information.
    unsafe fn set<T>(&self, kind: JOBOBJECTINFOCLASS, information: &T) -> io::Result<()> {
        // SAFETY: the pointer leads to such a structure, as the caller promises, and the size is its own.
        succeeded(unsafe {
            SetInformationJobObject(
                self.handle.as_raw_handle(),
                kind,
                ptr::from_ref(information).cast(),
                size_of::<T>() as u32,
            )
        })
    }

    /// Whether a process wanted more memory than it may have. Says so only once.
    pub fn has_reached_its_memory(&self) -> io::Result<bool> {
        let Some(messages) = &self.messages else { return Ok(false) };
        loop {
            let (mut message, mut key, mut details) = (0, 0, ptr::null_mut());
            // SAFETY: the port is open, and the pointers lead to values here. Windows only writes to them.
            let has_message = unsafe {
                GetQueuedCompletionStatus(messages.as_raw_handle(), &raw mut message, &raw mut key, &raw mut details, 0)
            };
            if has_message == 0 {
                let error = io::Error::last_os_error();
                return if error.raw_os_error() == Some(WAIT_TIMEOUT as i32) { Ok(false) } else { Err(error) };
            }
            if message == JOB_OBJECT_MSG_PROCESS_MEMORY_LIMIT {
                return Ok(true);
            }
        }
    }

    pub fn add(&self, process: &Child) -> io::Result<()> {
        // SAFETY: both handles are open as long as their owners exist.
        succeeded(unsafe { AssignProcessToJobObject(self.handle.as_raw_handle(), process.as_raw_handle()) })
    }

    /// Ends all of its processes.
    pub fn end(&self) -> io::Result<()> {
        // SAFETY: the handle is open as long as its owner exists.
        succeeded(unsafe { TerminateJobObject(self.handle.as_raw_handle(), 1) })
    }
}

fn new_port() -> io::Result<OwnedHandle> {
    // SAFETY: takes no pointers. Without a file, Windows makes a new port that belongs to none.
    let handle = unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, ptr::null_mut(), 0, 1) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle is new and nobody else closes it.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn succeeded(result: i32) -> io::Result<()> {
    if result == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
