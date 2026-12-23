//! T-ATTACH-02 with real foreign identities: the anonymous user, and this machine over the network.

#![allow(unsafe_code)]

use std::{fs::OpenOptions, io, thread};

use crate::support::{FakeTools, pipe_name};
use allsmith_attach_channel::{AttachClient, AttachServer};
use tokio::{net::windows::named_pipe::ServerOptions, runtime};
use windows_sys::Win32::{
    Foundation::ERROR_ACCESS_DENIED,
    Security::{ImpersonateAnonymousToken, RevertToSelf},
    System::Threading::GetCurrentThread,
};

fn open(name: &str) -> io::Result<()> {
    OpenOptions::new().read(true).write(true).open(name).map(drop)
}

/// Runs on its own thread, because the identity belongs to the thread.
fn open_as_anonymous(name: String) -> io::Result<()> {
    thread::spawn(move || {
        // SAFETY: the pseudo handle is always valid and the identity is reverted below.
        assert_ne!(unsafe { ImpersonateAnonymousToken(GetCurrentThread()) }, 0, "{}", io::Error::last_os_error());
        let opened = open(&name);
        // SAFETY: ends the impersonation started above.
        assert_ne!(unsafe { RevertToSelf() }, 0);
        opened
    })
    .join()
    .unwrap()
}

#[test]
fn t_attach_02_another_user_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let _server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    let refused = open_as_anonymous(pipe_name(folder.path())).unwrap_err();
    assert_eq!(refused.raw_os_error(), Some(ERROR_ACCESS_DENIED as i32), "{refused}");
    AttachClient::connect(folder.path()).unwrap();
}

#[test]
fn t_attach_02_a_remote_client_is_refused() {
    let over_network = |name: &str| name.replace(r"\\.\", r"\\127.0.0.1\");
    let runtime = runtime::Builder::new_current_thread().enable_io().build().unwrap();
    let _inside = runtime.enter();
    let control = format!(r"\\.\pipe\allsmith-test-{}", std::process::id());
    let _open_to_network = ServerOptions::new().reject_remote_clients(false).create(&control).unwrap();
    open(&over_network(&control)).expect("this machine must accept pipe connections over the network for this test");

    let folder = tempfile::tempdir().unwrap();
    let _server = AttachServer::start(folder.path(), FakeTools::new()).unwrap();
    assert!(open(&over_network(&pipe_name(folder.path()))).is_err());
    AttachClient::connect(folder.path()).unwrap();
}
