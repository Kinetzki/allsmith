//! The worker in a folder of its own, as after an incomplete installation.

#![allow(unsafe_code)]

use std::{env, fs, process};

use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::{Kernel as _, KernelError, KernelRequest};

/// The only test in this file, because the environment belongs to the whole process.
#[test]
fn t_kclient_04_a_worker_without_its_libraries_says_what_to_install() {
    let folder = env::temp_dir().join(format!("allsmith-worker-alone-{}", process::id()));
    fs::create_dir(&folder).unwrap();
    let program = folder.join("kernel-worker.exe");
    fs::copy(env!("CARGO_BIN_EXE_kernel-worker"), &program).unwrap();
    // SAFETY: always safe on Windows. Cargo puts the folder with the libraries into PATH.
    unsafe { env::set_var("PATH", "") };
    let answer = KernelClient::new(program).call(KernelRequest::Ping);
    fs::remove_dir_all(&folder).unwrap();
    let Err(KernelError::Unavailable { reason }) = answer else { panic!("{answer:?}") };
    assert!(reason.contains("Visual C++ Redistributable"), "{reason}");
}
