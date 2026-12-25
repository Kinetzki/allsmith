//! Where the router lies and how it starts.

use std::{
    ffi::OsString,
    iter,
    path::{Path, PathBuf},
};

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
        let folder = without_prefix(&program.with_file_name("router"));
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

/// Java crashes when a path begins with `\\?\`, as those from `canonicalize` do.
fn without_prefix(folder: &Path) -> PathBuf {
    let rest = folder.to_str().and_then(|folder| folder.strip_prefix(r"\\?\"));
    let on_drive = rest.filter(|rest| rest.as_bytes().get(1) == Some(&b':'));
    on_drive.map_or_else(|| folder.to_owned(), PathBuf::from)
}
