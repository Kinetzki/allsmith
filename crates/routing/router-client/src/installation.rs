//! Where the router lies and how it starts.

use std::{
    ffi::OsString,
    iter,
    path::{Path, PathBuf},
};

use allsmith_helper_process::installed_beside;

use crate::program::HELPER;

/// Freerouting's program without windows and servers.
const MAIN_CLASS: &str = "app.freerouting.cli.FreeroutingCli";

pub struct Installation {
    /// Java looks for its files relative to this and only knows backslashes there.
    pub program: PathBuf,
    /// Those that come before the router's own.
    pub arguments: Vec<OsString>,
}

impl Installation {
    /// The folder `router` next to a program, as `scripts/fetch-router.ps1` lays it out: Freerouting's Java archive and
    /// a runtime for it.
    pub fn beside(program: &Path) -> Self {
        let folder = installed_beside(program, HELPER);
        let archive = folder.join("freerouting.jar");
        let arguments = [
            // The router works in one thread. This saves memory and a thread for each core.
            "-XX:+UseSerialGC".into(),
            "-Djava.awt.headless=true".into(),
            "-cp".into(),
            archive.into_os_string(),
            MAIN_CLASS.into(),
        ];
        Self { program: folder.join(r"runtime\bin\java.exe"), arguments: arguments.into() }
    }

    /// Without these there is no use in trying.
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        let arguments = self.arguments.iter().map(Path::new).filter(|argument| argument.is_absolute());
        iter::once(&*self.program).chain(arguments)
    }
}
