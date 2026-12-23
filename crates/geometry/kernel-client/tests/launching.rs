//! Programs that do not start properly, behind the real client.

#![allow(unsafe_code)]

use std::{env, fs, path::Path, process};

use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest};
use windows_sys::Win32::System::Diagnostics::Debug::GetErrorMode;

fn reason(program: &Path) -> String {
    match KernelClient::new(program.into()).call(KernelRequest::Ping) {
        Err(KernelError::Unavailable { reason }) => reason,
        other => panic!("{other:?}"),
    }
}

/// The only test in this file, because the error mode belongs to the whole process.
#[test]
fn t_kclient_04_a_worker_that_does_not_start_says_why_and_what_to_do() {
    // SAFETY: only reads flags of this process.
    let error_mode = || unsafe { GetErrorMode() };
    let before = error_mode();
    assert_eq!(reason(Path::new("no/such/kernel-worker.exe")), "its program file is missing; reinstall allsmith");

    let library = "install the Microsoft Visual C++ Redistributable (x64)";
    let cases = [
        (0xC000_0135_u32, library),
        (0xC000_0139, library),
        (0xC000_0005, "it ended with exit code 0xC0000005; restart the computer"),
        (3, "it ended with exit code 3; restart the computer"),
    ];
    for (code, expected) in cases {
        let program = env::temp_dir().join(format!("allsmith-worker-{}-{code:x}.cmd", process::id()));
        fs::write(&program, format!("@exit {}\r\n", code as i32)).unwrap();
        let reason = reason(&program);
        fs::remove_file(&program).unwrap();
        assert!(reason.contains(expected), "{code:#x}: {reason}");
    }
    assert_eq!(error_mode(), before, "the setting for the worker is taken back");
}
