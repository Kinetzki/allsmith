//! Pipe instances that belong to the current Windows user, who alone can open them.

#![allow(unsafe_code)]

use std::{ffi::c_void, fs::File, io, os::windows::io::AsRawHandle, ptr, slice};

use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, LocalFree},
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
            SDDL_REVISION_1, SE_KERNEL_OBJECT,
        },
        GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY,
        TOKEN_USER, TokenUser,
    },
    System::{
        Pipes::PeekNamedPipe,
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instance {
    /// Fails when any process already holds the name.
    First,
    Further,
}

/// Must be called inside a tokio runtime with I/O enabled.
pub fn create(name: &str, instance: Instance) -> io::Result<NamedPipeServer> {
    let descriptor = current_user_only()?;
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let mut options = ServerOptions::new();
    options.first_pipe_instance(instance == Instance::First).reject_remote_clients(true);
    // SAFETY: `attributes` is fully initialized and it and the descriptor it points to outlive the call.
    unsafe { options.create_with_security_attributes_raw(name, (&raw mut attributes).cast()) }
}

/// Whether the pipe belongs to the current user. Someone else can take the name first and pose as
/// the app, but only an administrator can put another user's name on a pipe.
pub fn is_own(pipe: &File) -> io::Result<bool> {
    let mut owner: PSID = ptr::null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: the handle is open as long as `pipe` is borrowed, and both results have a valid place.
    let failure = unsafe {
        GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut descriptor,
        )
    };
    if failure != 0 {
        return Err(io::Error::from_raw_os_error(failure as i32));
    }
    let _descriptor = LocalMemory(descriptor);
    // SAFETY: `owner` points into the descriptor, which is still alive.
    let owner = unsafe { sid_text(owner) }?;
    Ok(owner == current_user_sid()?)
}

/// Whether something can be read without waiting. An error means that the other side is gone.
pub fn has_data(pipe: &File) -> io::Result<bool> {
    let mut waiting = 0;
    // SAFETY: the handle is open as long as `pipe` is borrowed, and only the byte count is asked for.
    check(unsafe {
        PeekNamedPipe(pipe.as_raw_handle(), ptr::null_mut(), 0, ptr::null_mut(), &mut waiting, ptr::null_mut())
    })?;
    Ok(waiting > 0)
}

/// Memory that Windows allocated with `LocalAlloc`.
struct LocalMemory(*mut c_void);

impl Drop for LocalMemory {
    fn drop(&mut self) {
        // SAFETY: the pointer came from a Windows call that hands over a `LocalAlloc` block.
        unsafe { LocalFree(self.0) };
    }
}

struct Token(HANDLE);

impl Drop for Token {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by this process and is closed only here.
        unsafe { CloseHandle(self.0) };
    }
}

fn current_user_only() -> io::Result<LocalMemory> {
    let user = current_user_sid()?;
    // Owned (O) by this user, also when the app runs as administrator. The protected list (D:P) has one entry:
    // allow (A) generic all (GA) to this user.
    let rules: Vec<u16> = format!("O:{user}D:P(A;;GA;;;{user})\0").encode_utf16().collect();
    let mut descriptor: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: `rules` is null-terminated and `descriptor` is a valid place for the result.
    check(unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            rules.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            ptr::null_mut(),
        )
    })?;
    Ok(LocalMemory(descriptor))
}

fn current_user_sid() -> io::Result<String> {
    let mut handle: HANDLE = ptr::null_mut();
    // SAFETY: `handle` is a valid place for the result.
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) })?;
    let token = Token(handle);

    // A TOKEN_USER is followed by its SID, which has at most 68 bytes. u64 keeps it aligned.
    let mut buffer = [0u64; 16];
    let mut length = 0;
    // SAFETY: the size passed is the size of `buffer`.
    check(unsafe {
        GetTokenInformation(token.0, TokenUser, buffer.as_mut_ptr().cast(), size_of_val(&buffer) as u32, &mut length)
    })?;
    // SAFETY: the call above filled `buffer` with a TOKEN_USER whose SID pointer points into it.
    unsafe { sid_text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid) }
}

/// # Safety
/// `sid` has to point to a valid SID.
unsafe fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text = ptr::null_mut();
    // SAFETY: the caller vouches for `sid`, and `text` is a valid place for the result.
    check(unsafe { ConvertSidToStringSidW(sid, &mut text) })?;
    let text = LocalMemory(text.cast());
    let start = text.0.cast::<u16>().cast_const();
    // SAFETY: Windows returned a null-terminated string at `start`, and `text` keeps it alive.
    let units = unsafe {
        let length = (0..).take_while(|&index| *start.add(index) != 0).count();
        slice::from_raw_parts(start, length)
    };
    String::from_utf16(units).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn check(succeeded: i32) -> io::Result<()> {
    if succeeded == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
