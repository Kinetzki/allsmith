//! The port to the program around the project: the app, or a server without a window.

use std::{io, path::Path};

use serde::Serialize;

use crate::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Program {
    App,
    /// It belongs to one project and saves every change at once.
    Server,
}

/// Whose log is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Current,
    Previous,
}

pub trait Host: Send + Sync {
    fn program(&self) -> Program;
    /// Of the project that the tools work on.
    fn folder(&self) -> &Path;
    /// The latest part of the log, which may begin in the middle of an entry. Nothing when that run has left none.
    fn log(&self, run: Run) -> io::Result<Option<String>>;
    /// Only the app has one.
    fn window(&self) -> Option<&dyn Window> {
        None
    }
}
