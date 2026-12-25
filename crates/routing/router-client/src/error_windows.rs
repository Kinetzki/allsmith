//! Keeps Windows from showing its own message when the router cannot run.

#![allow(unsafe_code)]

use windows_sys::Win32::System::Diagnostics::Debug::{
    GetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};

/// The started program inherits the setting. Without it, a program that lacks a library waits until someone closes the
/// message about that, and only then ends.
pub fn suppressed<T>(launch: impl FnOnce() -> T) -> T {
    // SAFETY: only reads flags of this process.
    let before = unsafe { GetErrorMode() };
    // SAFETY: only sets flags of this process.
    unsafe { SetErrorMode(before | SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
    let launched = launch();
    // SAFETY: as above.
    unsafe { SetErrorMode(before) };
    launched
}
