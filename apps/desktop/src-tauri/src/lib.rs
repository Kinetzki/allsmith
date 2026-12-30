//! The desktop app: exposes a session to the web view.
//!
//! Every command is a thin translation to `Session` as the user. Rules about documents live in
//! the core, never here.

pub mod agent_access;
pub mod app;
pub mod app_log;
pub mod background;
pub mod changes;
mod config_file;
pub mod dialogs;
pub mod drawings;
pub mod dxf;
pub mod events;
pub mod exchange;
pub mod flat_scenes;
pub mod library;
pub mod meshes;
mod picked;
pub mod production;
pub mod project;
pub mod queries;
pub mod routing;
pub mod settings;
pub mod simulation;
pub mod snapshots;
pub mod state;
pub mod tools;
pub mod window;
