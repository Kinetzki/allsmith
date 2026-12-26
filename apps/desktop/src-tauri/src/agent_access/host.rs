//! What the app offers to agents around the open project.

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use allsmith_agent_tools::{Host, Program, Run, Window};

use super::AppWindow;
use crate::app_log::AppLog;

pub struct AppHost {
    pub folder: PathBuf,
    /// Missing when no file could be written.
    pub log: Option<Arc<AppLog>>,
    pub window: Arc<AppWindow>,
}

impl Host for AppHost {
    fn program(&self) -> Program {
        Program::App
    }

    fn folder(&self) -> &Path {
        &self.folder
    }

    fn log(&self, run: Run) -> io::Result<Option<String>> {
        self.log.as_ref().map_or(Ok(None), |log| log.end_of(run))
    }

    fn window(&self) -> Option<&dyn Window> {
        Some(&*self.window)
    }
}
