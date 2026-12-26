use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use allsmith_agent_tools::{Host, Program, Run};

use crate::logging::RecentLog;

/// What this process offers around the project that it has opened without the app.
pub struct Server {
    pub folder: PathBuf,
    pub log: Arc<RecentLog>,
}

impl Host for Server {
    fn program(&self) -> Program {
        Program::Server
    }

    fn folder(&self) -> &Path {
        &self.folder
    }

    fn log(&self, run: Run) -> io::Result<Option<String>> {
        Ok((run == Run::Current).then(|| self.log.text()))
    }
}
