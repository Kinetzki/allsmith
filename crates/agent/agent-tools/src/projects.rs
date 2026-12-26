//! The port to the app's projects: which there are, and which of them is open.

use std::path::PathBuf;

use allsmith_session::{OpenedKicad, Recovery};
use serde::Serialize;

use crate::ToolError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KnownProject {
    pub name: String,
    pub folder: PathBuf,
    pub is_open: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct KnownProjects {
    pub projects: Vec<KnownProject>,
    /// Missing until the user has chosen a folder for projects of agents.
    pub new_projects_in: Option<PathBuf>,
}

/// The project that is open now.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub folder: PathBuf,
    pub revision: u64,
    pub recovery: Recovery,
    pub unsaved_changes: bool,
    /// What came from KiCad, when the project began with that.
    pub from_kicad: Option<OpenedKicad>,
}

/// Each method refuses whatever could lose work of the user, in the project or in the window.
pub trait ProjectDesk: Send + Sync {
    fn known(&self) -> Result<KnownProjects, ToolError>;
    /// `kicad` is a path inside the folder for new projects.
    fn create(&self, name: &str, kicad: Option<&str>) -> Result<Opened, ToolError>;
    /// Takes the name or the folder of a known project.
    fn open(&self, project: &str) -> Result<Opened, ToolError>;
    fn reload(&self) -> Result<Opened, ToolError>;
    fn close(&self) -> Result<(), ToolError>;
}
